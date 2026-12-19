//! Values that only their own `Reads` keep right: the one `Unique` that no machine needs, a
//! read that is not the first of a tuple, a generic value, and two values with one short name.
use core::marker::PhantomData;
use state_graph::NoShared;
use state_graph_wiring::*;

mod lamp {
    state_graph::machine! {
        name: Lamp;
        refusals: "value_names.lamp";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Turn }
        start: Off;
        final: [];
        transitions {
            Off + Turn => On;
            On + Turn => Off;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LampId(pub u32);

#[derive(HoldsMachine)]
#[machine(id = LampId)]
pub struct Lamp {
    machine: Locked<lamp::Lamp>,
}

/// No machine needs it as `Unique`; the value `Lit` alone does.
#[derive(HoldsMachine)]
#[machine(id = LampId)]
pub struct Beacon {
    machine: Locked<lamp::Lamp>,
}

/// Only the values of each lamp read it as `Unique`.
#[derive(HoldsMachine)]
#[machine(id = LampId)]
pub struct Gate {
    machine: Locked<lamp::Lamp>,
}

#[derive(Default, Wiring)]
pub struct App {
    // each value stands before the values it reads
    summary: Computed<Summary>,
    lit: Computed<Lit>,
    lamps_on: Computed<indoors::On>,
    beacons_on: Computed<outdoors::On>,
    lamp_count: Computed<Count<Lamp>>,
    beacon_count: Computed<Count<Beacon>>,
    lamps: Machines<Lamp>,
    beacons: Machines<Beacon>,
    gates: Machines<Gate>,
    flags: ComputedEach<Flag>,
    lit_lamps: ComputedEach<by_lamp::Lit>,
}

mod by_lamp {
    use super::*;
    /// It has the short name of a value of the whole app.
    pub struct Lit;
    macro_rules! lit {
        ($($app:ident)+) => {$(
            impl ComputeEach<$app> for Lit {
                type Of = Lamp;
                type Reads = SameId<Lamp>;
                type Out = bool;
                fn compute(_: &LampId, lamp: &Lamp) -> bool {
                    is_on(&lamp.machine)
                }
            }
        )+};
    }
    lit!(App RowsOnly);
}

fn is_on(machine: &Locked<lamp::Lamp>) -> bool {
    matches!(machine.get().state(), lamp::State::On(_))
}

/// A value of each lamp that reads the lamp, the one gate and, last, a value: the gate and the
/// value come second and third in the tuple.
pub struct Flag;
impl ComputeEach<App> for Flag {
    type Of = Lamp;
    type Reads = (
        SameId<Lamp>,
        MayBeMissing<Unique<Gate>>,
        Computed<Count<Beacon>>,
    );
    type Out = (bool, Option<bool>, usize);
    fn compute(
        _: &LampId,
        (lamp, gate, beacons): (&Lamp, Option<&Gate>, &usize),
    ) -> (bool, Option<bool>, usize) {
        (
            is_on(&lamp.machine),
            gate.map(|gate| is_on(&gate.machine)),
            *beacons,
        )
    }
}

/// How many machines of one type there are.
pub struct Count<T>(PhantomData<T>);
impl Compute<App> for Count<Lamp> {
    type Reads = Every<Lamp>;
    type Out = usize;
    fn compute(lamps: &Machines<Lamp>) -> usize {
        lamps.len()
    }
}
impl Compute<App> for Count<Beacon> {
    type Reads = Every<Beacon>;
    type Out = usize;
    fn compute(beacons: &Machines<Beacon>) -> usize {
        beacons.len()
    }
}

mod indoors {
    use super::*;
    pub struct On;
    impl Compute<App> for On {
        type Reads = Every<Lamp>;
        type Out = usize;
        fn compute(lamps: &Machines<Lamp>) -> usize {
            lamps
                .iter()
                .filter(|(_, lamp)| is_on(&lamp.machine))
                .count()
        }
    }
}

mod outdoors {
    use super::*;
    pub struct On;
    impl Compute<App> for On {
        type Reads = Every<Beacon>;
        type Out = usize;
        fn compute(beacons: &Machines<Beacon>) -> usize {
            beacons
                .iter()
                .filter(|(_, beacon)| is_on(&beacon.machine))
                .count()
        }
    }
}

pub struct Lit;
impl Compute<App> for Lit {
    type Reads = MayBeMissing<Unique<Beacon>>;
    type Out = Option<bool>;
    fn compute(beacon: Option<&Beacon>) -> Option<bool> {
        beacon.map(|beacon| is_on(&beacon.machine))
    }
}

/// Its values are the second and the fourth thing it reads.
pub struct Summary;
impl Compute<App> for Summary {
    type Reads = (
        Every<Lamp>,
        Computed<indoors::On>,
        MayBeMissing<Unique<Beacon>>,
        Computed<Count<Beacon>>,
    );
    type Out = String;
    fn compute(
        (lamps, on, beacon, beacons): (&Machines<Lamp>, &usize, Option<&Beacon>, &usize),
    ) -> String {
        format!(
            "{on} of {} on, {beacons} beacon, {}",
            lamps.len(),
            beacon.is_some()
        )
    }
}

macro_rules! lives_always {
    ($app:ident: $($name:ident)+) => {$(
        impl Wired<$app> for $name {
            type Needs = Nothing;
            fn lives_while(&self, (): ()) -> bool {
                true
            }
            type StartedBy = Outside;
            fn on_effect(
                &self,
                _: &LampId,
                _: &mut Outbox<$app, Self>,
                effect: state_graph::NoEffect,
            ) {
                match effect {}
            }
        }
    )+};
}
lives_always!(App: Lamp Beacon Gate);
lives_always!(RowsOnly: Lamp);

/// An app with a value of each machine and no value of the whole app.
#[derive(Default, Wiring)]
pub struct RowsOnly {
    lamps: Machines<Lamp>,
    lit: ComputedEach<by_lamp::Lit>,
}

impl Door for RowsOnly {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(_: &mut Outbox<RowsOnly, Outside>, (): ()) {}
}

#[derive(Debug)]
pub enum Event {
    Lamp(u32),
    Beacon(u32),
    Gate(u32),
    TurnLamp(u32),
    TurnTheBeacon,
}

impl Door for App {
    type Facts = ();
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        let off = || lamp::State::Off(lamp::Off);
        let turn = || lamp::Input::Turn(lamp::Turn);
        match event {
            Event::Lamp(id) => {
                out.spawn::<Lamp>(LampId(id), off(), NoShared, |machine| Lamp { machine });
            }
            Event::Beacon(id) => {
                out.spawn::<Beacon>(LampId(id), off(), NoShared, |machine| Beacon { machine });
            }
            Event::Gate(id) => {
                out.spawn::<Gate>(LampId(id), off(), NoShared, |machine| Gate { machine });
            }
            Event::TurnLamp(id) => {
                out.send_to::<Lamp>(LampId(id), turn(), Gone::Ignore("no lamp"));
            }
            // builds because the value `Lit` keeps a second beacon out
            Event::TurnTheBeacon => {
                out.send_maybe::<Unique<Beacon>>(turn(), Gone::Ignore("no beacon"));
            }
        }
    }
}

#[test]
fn a_value_alone_keeps_a_second_machine_out() {
    let mut program = Program::<App>::new();
    let report = program.send_all(
        &(),
        [Event::Beacon(1), Event::Beacon(2), Event::TurnTheBeacon],
    );
    assert_eq!(
        report.refused::<Beacon>(),
        [(LampId(2), Refused::Start(StartRefusal::OnlyOne))]
    );
    assert_eq!(report.moved::<Beacon>(), [LampId(1)]);
    assert_eq!(program.value::<Lit>(), &Some(true));
    // a type that no `Unique` names may have many
    let report = program.send_all(&(), [Event::Lamp(1), Event::Lamp(2)]);
    assert!(report.refused::<Lamp>().is_empty());
}

#[test]
fn every_read_of_a_tuple_comes_before_the_value() {
    let mut program = Program::<App>::new();
    let _ = program.send_all(&(), [Event::Lamp(1), Event::Lamp(2), Event::Beacon(1)]);
    assert_eq!(program.value::<Summary>(), "0 of 2 on, 1 beacon, true");
    let _ = program.send(&(), Event::TurnLamp(2));
    assert_eq!(program.value::<Summary>(), "1 of 2 on, 1 beacon, true");
}

#[test]
fn values_with_one_short_name_and_generic_values_can_be_told_apart() {
    let mut program = Program::<App>::new();
    let report = program.send(&(), Event::Lamp(1));
    let names: Vec<&str> = report.computed_changed.clone();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0].starts_with("Count<") && names[0].ends_with("Lamp>"));
    assert_eq!(names[1], "Summary");
    assert!(format!("{report:?}").contains("Summary"), "{report:?}");
    let report = program.send(&(), Event::TurnLamp(1));
    assert!(report.computed_changed[0].ends_with("indoors::On"));

    let text = Program::<App>::picture().text();
    assert!(text.contains("indoors::On"), "{text}");
    assert!(text.contains("outdoors::On"), "{text}");
    assert!(text.contains("reads Every<Beacon>"), "{text}");
    assert!(!text.contains("  Lamp>"), "{text}");
}

#[test]
fn a_value_of_each_machine_alone_keeps_a_second_machine_out() {
    let mut program = Program::<App>::new();
    let report = program.send_all(&(), [Event::Gate(1), Event::Gate(2)]);
    assert_eq!(
        report.refused::<Gate>(),
        [(LampId(2), Refused::Start(StartRefusal::OnlyOne))]
    );
    assert_eq!(report.moved::<Gate>(), []);
}

#[test]
fn a_value_of_each_machine_gets_every_read_of_its_tuple() {
    let mut program = Program::<App>::new();
    let _ = program.send_all(&(), [Event::Lamp(1), Event::Gate(1)]);
    assert_eq!(
        program.value_of::<Flag>(&LampId(1)),
        Some(&(false, Some(false), 0))
    );
    // only the third read changes
    let report = program.send(&(), Event::Beacon(1));
    assert_eq!(report.each_changed::<Flag>(), [LampId(1)]);
    assert_eq!(
        program.value_of::<Flag>(&LampId(1)),
        Some(&(false, Some(false), 1))
    );
    let text = Program::<App>::picture().text();
    assert!(
        text.contains("reads (SameId<Lamp>, MayBeMissing<Unique<Gate>>, Computed<Count<"),
        "{text}"
    );
}

#[test]
fn a_value_of_each_machine_and_a_whole_app_value_with_one_short_name_can_be_told_apart() {
    let mut program = Program::<App>::new();
    let report = program.send_all(&(), [Event::Lamp(1), Event::Beacon(1)]);
    let text = format!("{report:?}");
    assert!(text.contains("by_lamp::Lit: [LampId(1)]"), "{text}");
    assert!(
        report
            .computed_changed
            .iter()
            .any(|name| name.ends_with("value_names::Lit")),
        "{text}"
    );
}

#[test]
fn the_picture_of_an_app_with_only_values_of_each_machine_says_compute_is_not_shown() {
    let text = Program::<RowsOnly>::picture().text();
    assert!(text.contains("values of each machine\n  Lit"), "{text}");
    assert!(!text.contains("\nvalues\n"), "{text}");
    assert!(text.contains("what `compute` works out"), "{text}");
}
