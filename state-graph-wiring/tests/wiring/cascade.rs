//! What an ending machine's last messages can cause: another machine that must end in a second
//! sweep, and machines that end and start each other for ever until a limit stops them.

use state_graph::NoShared;
use state_graph_wiring::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FuseId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LampId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MakerId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PhoenixId(u32);

mod switch {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Flipped;
    state_graph::machine! {
        name: Switch;
        refusals: "cascade.switch";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Flip }
        reactions { flipped -> Flipped; }
        start: Off;
        final: [];
        transitions { Off + Flip => On; On + Flip => Off; }
    }
    fn flipped(_: &Change<'_>) -> Vec<Flipped> {
        vec![Flipped]
    }
}

fn flip() -> switch::Input {
    switch::Input::Flip(switch::Flip)
}

fn is_off(machine: &Locked<switch::Switch>) -> bool {
    matches!(machine.get().state(), switch::State::Off(_))
}

/// Lives while off. When it ends it flips the lamp with its number.
#[derive(Clone, HoldsMachine)]
#[machine(id = FuseId)]
struct Fuse {
    machine: Locked<switch::Switch>,
}
/// Lives while off.
#[derive(Clone, HoldsMachine)]
#[machine(id = LampId)]
struct Lamp {
    machine: Locked<switch::Switch>,
}
/// Every flip of it starts a phoenix.
#[derive(Clone, HoldsMachine)]
#[machine(id = MakerId)]
struct Maker {
    machine: Locked<switch::Switch>,
}
/// Never lives: it ends in the first sweep after it is started, and tells its maker.
#[derive(Clone, HoldsMachine)]
#[machine(id = PhoenixId)]
struct Phoenix {
    machine: Locked<switch::Switch>,
}

#[derive(Default, Clone, Wiring)]
struct Cascade {
    fuses: Machines<Fuse>,
    lamps: Machines<Lamp>,
    makers: Machines<Maker>,
    phoenixes: Machines<Phoenix>,
}

impl Wired<Cascade> for Fuse {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        is_off(&self.machine)
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &FuseId, _: &mut Outbox<Cascade, Self>, _: switch::Effect) {}
    fn on_end(&self, id: &FuseId, out: &mut Outbox<Cascade, Nothing>) {
        out.send_to::<Lamp>(LampId(id.0), flip(), Gone::Ignore("no lamp"));
    }
}

impl Wired<Cascade> for Lamp {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        is_off(&self.machine)
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &LampId, _: &mut Outbox<Cascade, Self>, _: switch::Effect) {}
}

impl Wired<Cascade> for Maker {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &MakerId, out: &mut Outbox<Cascade, Self>, _: switch::Effect) {
        out.spawn::<Phoenix>(
            PhoenixId(1),
            switch::State::Off(switch::Off),
            NoShared,
            |machine| Phoenix { machine },
        );
    }
}

impl Wired<Cascade> for Phoenix {
    const MAY_OUTLIVE: Option<&'static str> = Some("it ends at once, whatever started it");
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        false
    }
    type StartedBy = Maker;
    fn on_effect(&self, _: &PhoenixId, _: &mut Outbox<Cascade, Self>, _: switch::Effect) {}
    fn on_end(&self, _: &PhoenixId, out: &mut Outbox<Cascade, Nothing>) {
        out.send_to::<Maker>(MakerId(1), flip(), Gone::Ignore("no maker"));
    }
}

#[derive(Clone, Debug)]
enum Event {
    Fuse(u32),
    Lamp(u32),
    FlipFuse(u32),
    Maker,
    FlipMaker,
    Batch(Vec<Event>),
}

fn off() -> switch::State {
    switch::State::Off(switch::Off)
}

impl Door for Cascade {
    type Facts = ();
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<Cascade, Outside>, event: Event) {
        match event {
            Event::Batch(events) => {
                for event in events {
                    Cascade::door(out, event);
                }
            }
            Event::Fuse(id) => {
                out.spawn::<Fuse>(FuseId(id), off(), NoShared, |machine| Fuse { machine })
            }
            Event::Lamp(id) => {
                out.spawn::<Lamp>(LampId(id), off(), NoShared, |machine| Lamp { machine })
            }
            Event::FlipFuse(id) => out.send_to::<Fuse>(FuseId(id), flip(), Gone::Ignore("no fuse")),
            Event::Maker => {
                out.spawn::<Maker>(MakerId(1), off(), NoShared, |machine| Maker { machine })
            }
            Event::FlipMaker => out.send_to::<Maker>(MakerId(1), flip(), Gone::Ignore("no maker")),
        }
    }
}

#[test]
fn what_an_ending_machine_says_can_end_another_in_a_second_sweep() {
    let mut program = Program::<Cascade>::new();
    let _ = program.send_all(&(), [Event::Fuse(1), Event::Lamp(1), Event::Lamp(2)]);
    // the fuse goes, its last message flips lamp 1, and lamp 1 goes in the sweep after that
    let report = program.send(&(), Event::FlipFuse(1));
    assert_eq!(report.removed::<Fuse>(), [FuseId(1)]);
    assert_eq!(report.removed::<Lamp>(), [LampId(1)]);
    assert_eq!(program.app().lamps.len(), 1);
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_second_sweep_asks_only_about_what_changed_since_the_first() {
    let mut program = Program::<Cascade>::new();
    let _ = program.send_all(&(), [Event::Fuse(1), Event::Lamp(1)]);
    // 200 lamps start and the fuse ends in one round: the first sweep asks about all of them,
    // and the second only about lamp 1, which the fuse's last message flipped
    let mut batch: Vec<Event> = (2..=201).map(Event::Lamp).collect();
    batch.push(Event::FlipFuse(1));
    let report = program.send(&(), Event::Batch(batch));
    assert_eq!(report.removed::<Lamp>(), [LampId(1)]);
    assert!(
        report.life_checks <= 210,
        "{} checks for 201 machines asked and one asked again",
        report.life_checks
    );
}

fn phoenix_program() -> Program<Cascade> {
    let mut program = Program::<Cascade>::new();
    let _ = program.send(&(), Event::Maker);
    program
}

/// What is left after a stop: nothing lives in the phoenix list, and the program still works.
fn assert_stopped_cleanly(program: &mut Program<Cascade>, report: &Report<Cascade>, limit: &str) {
    let why = report.stopped.as_deref().unwrap_or("");
    assert!(why.starts_with(limit), "{why}");
    assert!(program.app().phoenixes.is_empty());
    assert!(program.audit(&()).is_ok());
    // the program can be used after the stop
    let again = program.send(&(), Event::Lamp(1));
    assert_eq!(again.added::<Lamp>(), [LampId(1)]);
}

#[test]
fn machines_that_end_and_start_each_other_are_stopped_by_the_repeat_limit() {
    let mut program = phoenix_program();
    let report = program.send(&(), Event::FlipMaker);
    assert_stopped_cleanly(&mut program, &report, "cap_repeats");
    // the sender in the sentence is the ending machine, not "Nothing"
    let why = report.stopped.as_deref().unwrap_or("");
    assert!(why.contains("from Phoenix PhoenixId(1)"), "{why}");
}

#[test]
fn machines_that_end_and_start_each_other_are_stopped_by_the_spawn_limit() {
    let mut program = phoenix_program();
    program.cap_spawns(50);
    let report = program.send(&(), Event::FlipMaker);
    assert_stopped_cleanly(&mut program, &report, "cap_spawns");
}

#[test]
fn machines_that_end_and_start_each_other_are_stopped_by_the_step_limit() {
    let mut program = phoenix_program();
    program.cap_steps(100);
    let report = program.send(&(), Event::FlipMaker);
    assert_stopped_cleanly(&mut program, &report, "cap_steps");
}

#[test]
fn nothing_runs_after_a_limit_stops_the_round_in_a_sweep() {
    let mut program = Program::<Cascade>::new();
    let _ = program.send_all(
        &(),
        [
            Event::Fuse(1),
            Event::Fuse(2),
            Event::Fuse(3),
            Event::Lamp(1),
            Event::Lamp(2),
            Event::Lamp(3),
        ],
    );
    // one message of the fuses' last words fits, the second one hits the limit inside the sweep
    program.cap_steps(1);
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::FlipFuse(1),
            Event::FlipFuse(2),
            Event::FlipFuse(3),
        ]),
    );
    assert!(report
        .stopped
        .as_deref()
        .is_some_and(|why| why.starts_with("cap_steps")));
    // the three flips of the door ran; the message that was waiting when the limit hit did not
    assert_eq!(report.steps, 3);
    assert!(report.moved::<Lamp>().is_empty());
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_stop_still_removes_and_throws_away_last_messages() {
    let mut program = Program::<Cascade>::new();
    let _ = program.send_all(&(), [Event::Maker, Event::Fuse(5), Event::Lamp(5)]);
    program.cap_spawns(0);
    // the fuse is flipped, then the maker's first phoenix hits the limit: the round stops
    let report = program.send(
        &(),
        Event::Batch(vec![Event::FlipFuse(5), Event::FlipMaker]),
    );
    assert!(report
        .stopped
        .as_deref()
        .is_some_and(|why| why.starts_with("cap_spawns")));
    // the fuse is still removed after the stop; its last message to the lamp is thrown away
    assert_eq!(report.removed::<Fuse>(), [FuseId(5)]);
    assert_eq!(report.dropped, 1);
    assert!(report.removed::<Lamp>().is_empty());
    match program.app().lamps.get(&LampId(5)) {
        Some(lamp) => assert!(is_off(&lamp.machine)),
        None => panic!("the lamp was flipped by a message that should have been thrown away"),
    }
    assert!(program.audit(&()).is_ok());
}

mod counting {
    //! Machines that live while others exist: they end one sweep after what they count.
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct BulbId(pub u32);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct CounterId(pub u32);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct TallyId(pub u32);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct WatcherId(pub u32);

    /// Lives while off.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = BulbId)]
    pub struct Bulb {
        machine: Locked<switch::Switch>,
    }
    /// Lives while there is any bulb.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = CounterId)]
    pub struct Counter {
        machine: Locked<switch::Switch>,
    }
    /// Lives while there is any counter.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = TallyId)]
    pub struct Tally {
        machine: Locked<switch::Switch>,
    }

    /// Lives while every bulb is off.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = WatcherId)]
    pub struct Watcher {
        machine: Locked<switch::Switch>,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct Count {
        bulbs: Machines<Bulb>,
        counters: Machines<Counter>,
        tallies: Machines<Tally>,
        watchers: Machines<Watcher>,
    }

    impl Wired<Count> for Bulb {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            is_off(&self.machine)
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &BulbId, out: &mut Outbox<Count, Self>, _: switch::Effect) {
            // one message more, so a limit of no steps stops the round right after the flip
            out.send_to::<Counter>(CounterId(1), flip(), Gone::Ignore("no counter"));
        }
    }
    impl Wired<Count> for Counter {
        type Needs = Every<Bulb>;
        fn lives_while(&self, bulbs: &Machines<Bulb>) -> bool {
            !bulbs.is_empty()
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &CounterId, _: &mut Outbox<Count, Self>, _: switch::Effect) {}
    }
    impl Wired<Count> for Tally {
        type Needs = Every<Counter>;
        fn lives_while(&self, counters: &Machines<Counter>) -> bool {
            !counters.is_empty()
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &TallyId, _: &mut Outbox<Count, Self>, _: switch::Effect) {}
    }

    impl Wired<Count> for Watcher {
        type Needs = Every<Bulb>;
        fn lives_while(&self, bulbs: &Machines<Bulb>) -> bool {
            bulbs.iter().all(|(_, bulb)| is_off(&bulb.machine))
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &WatcherId, _: &mut Outbox<Count, Self>, _: switch::Effect) {}
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Start,
        /// A second bulb and a watcher.
        StartWatching,
        Flip,
    }

    impl Door for Count {
        type Facts = ();
        type Event = Do;
        type Out = ();
        fn door(out: &mut Outbox<Count, Outside>, event: Do) {
            match event {
                Do::Start => {
                    out.spawn::<Bulb>(BulbId(1), off(), NoShared, |machine| Bulb { machine });
                    out.spawn::<Counter>(CounterId(1), off(), NoShared, |machine| Counter {
                        machine,
                    });
                    out.spawn::<Tally>(TallyId(1), off(), NoShared, |machine| Tally { machine });
                }
                Do::StartWatching => {
                    out.spawn::<Bulb>(BulbId(2), off(), NoShared, |machine| Bulb { machine });
                    out.spawn::<Watcher>(WatcherId(1), off(), NoShared, |machine| Watcher {
                        machine,
                    });
                }
                Do::Flip => out.send_to::<Bulb>(BulbId(1), flip(), Gone::Ignore("no bulb")),
            }
        }
    }

    #[test]
    fn a_machine_counting_what_just_ended_ends_too_in_the_same_round() {
        let mut program = Program::<Count>::new();
        let _ = program.send(&(), Do::Start);
        assert!(program.audit(&()).is_ok());
        let report = program.send(&(), Do::Flip);
        assert_eq!(report.removed::<Bulb>(), [BulbId(1)]);
        assert_eq!(report.removed::<Counter>(), [CounterId(1)]);
        assert_eq!(report.removed::<Tally>(), [TallyId(1)]);
        assert!(program.audit(&()).is_ok());
    }

    #[test]
    fn a_machine_counting_what_just_ended_ends_too_after_a_stop() {
        let mut program = Program::<Count>::new();
        let _ = program.send(&(), Do::Start);
        // the flip runs, its effect's message hits the limit: the bulb is on when the round stops
        program.cap_steps(0);
        let report = program.send(&(), Do::Flip);
        assert!(report.stopped.is_some());
        assert_eq!(report.removed::<Bulb>(), [BulbId(1)]);
        assert_eq!(report.removed::<Counter>(), [CounterId(1)]);
        assert_eq!(report.removed::<Tally>(), [TallyId(1)]);
        assert!(program.audit(&()).is_ok());
    }

    #[test]
    fn a_machine_counting_what_is_ending_sees_only_what_stays() {
        let mut program = Program::<Count>::new();
        let _ = program.send_all(&(), [Do::Start, Do::StartWatching]);
        // bulb 1 goes on and ends; the watcher lives while every bulb is off, and the bulb that
        // is ending is not there for it to see
        let report = program.send(&(), Do::Flip);
        assert_eq!(report.removed::<Bulb>(), [BulbId(1)]);
        assert!(report.removed::<Watcher>().is_empty());
        assert_eq!(program.app().watchers.len(), 1);
        assert_eq!(program.app().bulbs.len(), 1);
        assert!(program.audit(&()).is_ok());
    }
}
