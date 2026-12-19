//! Sending to what a machine needs, sending to what may be missing, and the one-machine rule
//! of `Unique`.

use state_graph::NoShared;
use state_graph_wiring::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlaceId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ChiefId(u32);

mod switch {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Flipped;
    state_graph::machine! {
        name: Switch;
        refusals: "needed.switch";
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

/// What a room, a guest and a loner send to: found by id.
#[derive(Clone, HoldsMachine)]
#[machine(id = PlaceId)]
struct Hall {
    machine: Locked<switch::Switch>,
}
/// The one machine that `Guest` and `Loner` read through `Unique`.
#[derive(Clone, HoldsMachine)]
#[machine(id = ChiefId)]
struct Chief {
    machine: Locked<switch::Switch>,
}
/// Needs the hall with its id: its flip is passed on to that hall.
#[derive(Clone, HoldsMachine)]
#[machine(id = PlaceId)]
struct Room {
    machine: Locked<switch::Switch>,
}
/// Needs the chief: its flip is passed on to it.
#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
struct Guest {
    machine: Locked<switch::Switch>,
}
/// Needs nothing: its flip goes to the hall and to the chief if they are there.
#[derive(Clone, HoldsMachine)]
#[machine(id = PlaceId)]
struct Loner {
    machine: Locked<switch::Switch>,
}

#[derive(Default, Clone, Wiring)]
struct Needed {
    halls: Machines<Hall>,
    chiefs: Machines<Chief>,
    rooms: Machines<Room>,
    guests: Machines<Guest>,
    loners: Machines<Loner>,
}

fn flip() -> switch::Input {
    switch::Input::Flip(switch::Flip)
}

impl Wired<Needed> for Hall {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &PlaceId, _: &mut Outbox<Needed, Self>, _: switch::Effect) {}
}

impl Wired<Needed> for Chief {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &ChiefId, _: &mut Outbox<Needed, Self>, _: switch::Effect) {}
}

impl Wired<Needed> for Room {
    type Needs = SameId<Hall>;
    fn lives_while(&self, _hall: &Hall) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &PlaceId, out: &mut Outbox<Needed, Self>, _: switch::Effect) {
        out.send::<SameId<Hall>>(flip());
    }
}

impl Wired<Needed> for Guest {
    type Needs = Unique<Chief>;
    fn lives_while(&self, _chief: &Chief) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, out: &mut Outbox<Needed, Self>, _: switch::Effect) {
        out.send::<Unique<Chief>>(flip());
    }
}

impl Wired<Needed> for Loner {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &PlaceId, out: &mut Outbox<Needed, Self>, _: switch::Effect) {
        out.send_maybe::<SameId<Hall>>(flip(), Gone::Ignore("no hall"));
        out.send_maybe::<Unique<Chief>>(flip(), Gone::Report(&NoChief));
    }
}

#[derive(Debug)]
struct NoChief;
impl Code for NoChief {
    fn code(&self) -> &'static str {
        "chief_missing"
    }
}

#[derive(Clone, Debug)]
enum Event {
    Batch(Vec<Event>),
    Hall(u32),
    Chief(u32),
    RestoreChief(u32),
    Room(u32),
    Guest(u32),
    Loner(u32),
    FlipRoom(u32),
    FlipGuest(u32),
    FlipLoner(u32),
}

fn off() -> switch::State {
    switch::State::Off(switch::Off)
}

impl Door for Needed {
    type Facts = ();
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<Needed, Outside>, event: Event) {
        match event {
            Event::Batch(events) => {
                for event in events {
                    Needed::door(out, event);
                }
            }
            Event::Hall(id) => {
                out.spawn::<Hall>(PlaceId(id), off(), NoShared, |machine| Hall { machine })
            }
            Event::Chief(id) => {
                out.spawn::<Chief>(ChiefId(id), off(), NoShared, |machine| Chief { machine })
            }
            Event::RestoreChief(id) => out.restore::<Chief>(
                ChiefId(id),
                Chief {
                    machine: Locked::at(off(), NoShared),
                },
            ),
            Event::Room(id) => {
                out.spawn::<Room>(PlaceId(id), off(), NoShared, |machine| Room { machine })
            }
            Event::Guest(id) => {
                out.spawn::<Guest>(id, off(), NoShared, |machine| Guest { machine })
            }
            Event::Loner(id) => {
                out.spawn::<Loner>(PlaceId(id), off(), NoShared, |machine| Loner { machine })
            }
            Event::FlipRoom(id) => {
                out.send_to::<Room>(PlaceId(id), flip(), Gone::Ignore("no room"))
            }
            Event::FlipGuest(id) => out.send_to::<Guest>(id, flip(), Gone::Ignore("no guest")),
            Event::FlipLoner(id) => {
                out.send_to::<Loner>(PlaceId(id), flip(), Gone::Ignore("no loner"))
            }
        }
    }
}

fn on(program: &Program<Needed>, hall: u32) -> bool {
    match program.app().halls.get(&PlaceId(hall)) {
        Some(hall) => matches!(hall.machine().get().state(), switch::State::On(_)),
        None => panic!("no hall {hall}"),
    }
}

fn chief_on(program: &Program<Needed>, chief: u32) -> bool {
    match program.app().chiefs.get(&ChiefId(chief)) {
        Some(chief) => matches!(chief.machine().get().state(), switch::State::On(_)),
        None => panic!("no chief {chief}"),
    }
}

#[test]
fn an_answer_reaches_the_machine_with_my_id() {
    let mut program = Program::<Needed>::new();
    let _ = program.send_all(&(), [Event::Hall(3), Event::Hall(4), Event::Room(3)]);
    let report = program.send(&(), Event::FlipRoom(3));
    assert!(on(&program, 3));
    assert!(!on(&program, 4));
    assert_eq!(report.moved::<Hall>(), [PlaceId(3)]);
    assert!(report.broken::<Hall>().is_empty());
}

#[test]
fn a_needed_unique_machine_gets_the_message() {
    let mut program = Program::<Needed>::new();
    let _ = program.send_all(&(), [Event::Chief(1), Event::Guest(8)]);
    let report = program.send(&(), Event::FlipGuest(8));
    assert!(chief_on(&program, 1));
    assert_eq!(report.moved::<Chief>(), [ChiefId(1)]);
    assert!(report.broken::<Chief>().is_empty());
}

#[test]
fn send_maybe_reaches_the_machine_when_it_is_there() {
    let mut program = Program::<Needed>::new();
    let _ = program.send_all(&(), [Event::Hall(3), Event::Chief(1), Event::Loner(3)]);
    let report = program.send(&(), Event::FlipLoner(3));
    assert!(on(&program, 3));
    assert!(chief_on(&program, 1));
    assert!(report.ignored::<Hall>().is_empty());
    assert!(report.gone::<Chief>().is_empty());
}

#[test]
fn send_maybe_follows_its_gone_when_it_is_not() {
    let mut program = Program::<Needed>::new();
    let _ = program.send(&(), Event::Loner(3));
    let report = program.send(&(), Event::FlipLoner(3));
    // the hall is named by the id the loner holds; the chief is one machine with no id to name
    assert_eq!(report.ignored::<Hall>(), [(Some(PlaceId(3)), "no hall")]);
    assert_eq!(report.gone::<Chief>().len(), 1);
    assert_eq!(report.gone::<Chief>()[0].0, None);
    assert_eq!(report.gone::<Chief>()[0].1.code(), "chief_missing");
    assert!(report.broken::<Hall>().is_empty());
    assert!(report.broken::<Chief>().is_empty());
}

#[test]
fn a_send_to_what_is_not_there_is_broken_not_ignored() {
    let mut program = Program::<Needed>::new();
    // a room whose hall was never started, and a guest with no chief: each needs what is not
    // there, and each is told something before the sweep at the end of the round ends it
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Room(9),
            Event::Guest(2),
            Event::FlipRoom(9),
            Event::FlipGuest(2),
        ]),
    );
    assert_eq!(report.broken::<Hall>(), [Some(PlaceId(9))]);
    assert_eq!(report.broken::<Chief>(), [None]);
    assert_eq!(report.removed::<Room>(), [PlaceId(9)]);
    assert_eq!(report.removed::<Guest>(), [2]);
    assert!(program.app().rooms.is_empty());
    assert!(report.ignored::<Hall>().is_empty());
    assert!(report.gone::<Chief>().is_empty());
}

#[test]
fn a_second_machine_of_a_type_read_through_unique_is_refused() {
    let mut program = Program::<Needed>::new();
    let _ = program.send(&(), Event::Chief(1));
    let report = program.send(&(), Event::Chief(2));
    assert_eq!(
        report.refused::<Chief>(),
        [(ChiefId(2), Refused::Start(StartRefusal::OnlyOne))]
    );
    assert!(report.added::<Chief>().is_empty());
    let report = program.send(&(), Event::RestoreChief(3));
    assert_eq!(
        report.refused::<Chief>(),
        [(ChiefId(3), Refused::Start(StartRefusal::OnlyOne))]
    );
    assert!(report.restored::<Chief>().is_empty());
    assert_eq!(program.app().chiefs.len(), 1);
}

#[test]
fn a_type_read_only_through_same_id_may_have_many() {
    let mut program = Program::<Needed>::new();
    let report = program.send_all(&(), [Event::Hall(1), Event::Hall(2), Event::Hall(3)]);
    assert_eq!(report.added::<Hall>().len(), 3);
    assert!(report.refused::<Hall>().is_empty());
}
