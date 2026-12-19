//! A machine with a parent of another type: the link is read when the machine is added, the
//! child ends with its parent, and a machine started by another needs it or says why not.
//! Halls hold rooms, and a room holds shelves; the shelves are started by the room's effect.

use state_graph::NoShared;
use state_graph_wiring::__private::Moment;
use state_graph_wiring::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

mod gate {
    state_graph::machine! {
        name: Gate;
        refusals: "parent_links.gate";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Close }
        start: Open;
        final: [Shut];

        transitions {
            Open + Close => Shut;
            Shut + Close => unchanged("already shut");
        }
    }
}

mod room {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Knocked;
    #[derive(Clone, Debug, PartialEq)]
    pub struct Stacked;

    state_graph::machine! {
        name: Room;
        refusals: "parent_links.room";
        derive: Debug, Clone, PartialEq;

        states { Idle, Rapped, Piled }
        inputs { Knock, Stack }
        reactions { knocked -> Knocked; stacked -> Stacked; }
        start: Idle;
        final: [Rapped, Piled];

        transitions {
            Idle + Knock => Rapped;
            Idle + Stack => Piled;
            Rapped + [Knock, Stack] => unchanged("done");
            Piled + [Knock, Stack] => unchanged("done");
        }
    }

    fn knocked(change: &Change<'_>) -> Vec<Knocked> {
        match change.new {
            State::Rapped(_) => vec![Knocked],
            _ => vec![],
        }
    }

    fn stacked(change: &Change<'_>) -> Vec<Stacked> {
        match change.new {
            State::Piled(_) => vec![Stacked],
            _ => vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HallId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RoomId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ShelfId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct GiftId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = HallId)]
struct Hall {
    machine: Locked<gate::Gate>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = RoomId)]
struct Room {
    machine: Locked<room::Room>,
    /// The hall it was put in. The program reads it once, when the room is added.
    hall: Option<HallId>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = ShelfId)]
struct Shelf {
    machine: Locked<gate::Gate>,
    room: Option<RoomId>,
}

/// Needs the room with its own id.
#[derive(Clone, HoldsMachine)]
#[machine(id = RoomId)]
struct Nook {
    machine: Locked<gate::Gate>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = GiftId)]
struct Gift {
    machine: Locked<gate::Gate>,
}

// The app lists what depends on others first, so the order of the fields is not the order of
// the levels.
#[derive(Default, Clone, Wiring)]
struct App {
    gifts: Machines<Gift>,
    nooks: Machines<Nook>,
    shelves: Machines<Shelf>,
    rooms: Machines<Room>,
    halls: Machines<Hall>,
}

impl HasParent<Hall> for Room {
    fn parent_id(&self) -> Option<HallId> {
        ASKS.with(|asks| asks.set(asks.get() + 1));
        self.hall
    }
}

impl HasParent<Room> for Shelf {
    fn parent_id(&self) -> Option<RoomId> {
        self.room
    }
}

/// What the next stacked room gets wrong when it starts its shelf and nook: 0 nothing, 1 names
/// the next room, 2 names no parent.
#[derive(Clone, Copy, PartialEq)]
enum Mistake {
    None,
    NextRoom,
    NoParent,
}

thread_local! {
    /// How often `parent_id` of a room was asked.
    static ASKS: Cell<u32> = const { Cell::new(0) };
    static MISTAKE: Cell<Mistake> = const { Cell::new(Mistake::None) };
    /// For each time a room was asked: its id, and whether it had a hall to look at.
    static ASKED: RefCell<Vec<(u32, bool)>> = const { RefCell::new(Vec::new()) };
}

fn asked() -> Vec<(u32, bool)> {
    ASKED.with(|asked| asked.borrow_mut().drain(..).collect())
}

impl Wired<App> for Hall {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        matches!(self.machine.get().state(), gate::State::Open(_))
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &HallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
    fn on_end(&self, id: &HallId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Hall", id.0));
    }
}

impl Wired<App> for Room {
    type Needs = Parent<Hall>;
    fn lives_while(&self, hall: Option<&Hall>) -> bool {
        ASKED.with(|asked| asked.borrow_mut().push((0, hall.is_some())));
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, id: &RoomId, out: &mut Outbox<App, Self>, effect: room::Effect) {
        match effect {
            room::Effect::Knocked(_) => out.send_maybe::<Parent<Hall>>(
                gate::Input::Close(gate::Close),
                Gone::Ignore("no hall"),
            ),
            room::Effect::Stacked(_) => {
                let mistake = MISTAKE.with(Cell::get);
                let other = RoomId(id.0 + 1);
                let (room, nook) = match mistake {
                    Mistake::None => (Some(*id), *id),
                    Mistake::NextRoom => (Some(other), other),
                    Mistake::NoParent => (None, *id),
                };
                out.spawn::<Shelf>(
                    ShelfId(id.0),
                    gate::State::Open(gate::Open),
                    NoShared,
                    move |machine| Shelf { machine, room },
                );
                out.spawn::<Nook>(nook, gate::State::Open(gate::Open), NoShared, |machine| {
                    Nook { machine }
                });
                out.spawn::<Gift>(
                    GiftId(id.0),
                    gate::State::Open(gate::Open),
                    NoShared,
                    |machine| Gift { machine },
                );
            }
        }
    }
    fn on_end(&self, id: &RoomId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Room", id.0));
    }
}

impl Wired<App> for Shelf {
    type Needs = Parent<Room>;
    fn lives_while(&self, room: Option<&Room>) -> bool {
        room.is_some()
    }
    type StartedBy = Room;
    fn on_effect(&self, _: &ShelfId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
    fn on_end(&self, id: &ShelfId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Shelf", id.0));
    }
}

impl Wired<App> for Nook {
    type Needs = SameId<Room>;
    fn lives_while(&self, _: &Room) -> bool {
        true
    }
    type StartedBy = Room;
    fn on_effect(&self, _: &RoomId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Wired<App> for Gift {
    type Needs = Nothing;
    const MAY_OUTLIVE: Option<&'static str> = Some("a gift stays when the room that gave it goes");
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Room;
    fn on_effect(&self, _: &GiftId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Output {
    Left(&'static str, u32),
}

#[derive(Clone, Debug)]
enum Event {
    Hall(HallId),
    Room(RoomId, Option<HallId>),
    RestoreRoom(RoomId, Option<HallId>),
    RestoreHall(HallId),
    CloseHall(HallId),
    Knock(RoomId),
    Stack(RoomId),
    /// Changes the hall written in the room's own struct.
    MoveRoom(RoomId, Option<HallId>),
    Batch(Vec<Event>),
}

impl Door for App {
    type Facts = ();
    type Event = Event;
    type Out = Output;
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Batch(events) => {
                for event in events {
                    App::door(out, event);
                }
            }
            Event::Hall(id) => {
                out.spawn::<Hall>(id, gate::State::Open(gate::Open), NoShared, |machine| {
                    Hall { machine }
                })
            }
            Event::Room(id, hall) => out.spawn::<Room>(
                id,
                room::State::Idle(room::Idle),
                NoShared,
                move |machine| Room { machine, hall },
            ),
            Event::RestoreRoom(id, hall) => out.restore::<Room>(
                id,
                Room {
                    machine: Locked::at(room::State::Idle(room::Idle), NoShared),
                    hall,
                },
            ),
            Event::RestoreHall(id) => out.restore::<Hall>(
                id,
                Hall {
                    machine: Locked::at(gate::State::Open(gate::Open), NoShared),
                },
            ),
            Event::CloseHall(id) => out.send_to::<Hall>(
                id,
                gate::Input::Close(gate::Close),
                Gone::Ignore("no such hall"),
            ),
            Event::Knock(id) => out.send_to::<Room>(
                id,
                room::Input::Knock(room::Knock),
                Gone::Ignore("no such room"),
            ),
            Event::Stack(id) => out.send_to::<Room>(
                id,
                room::Input::Stack(room::Stack),
                Gone::Ignore("no such room"),
            ),
            Event::MoveRoom(id, hall) => {
                out.edit::<Room>(id, Gone::Ignore("no such room"), move |room| {
                    room.hall = hall
                })
            }
        }
    }
}

fn halls_and_rooms() -> Program<App> {
    let mut program = Program::<App>::new();
    let _ = program.send(
        &(),
        Event::Batch(vec![
            Event::Hall(HallId(1)),
            Event::Hall(HallId(2)),
            Event::Room(RoomId(1), Some(HallId(1))),
            Event::Room(RoomId(2), Some(HallId(1))),
            Event::Room(RoomId(3), Some(HallId(2))),
            Event::Room(RoomId(4), None),
        ]),
    );
    program
}

#[test]
fn parent_id_is_asked_once_for_a_start_and_once_for_a_restore() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Hall(HallId(1)));
    ASKS.with(|asks| asks.set(0));
    let report = program.send(&(), Event::Room(RoomId(1), Some(HallId(1))));
    assert_eq!(report.added::<Room>(), [RoomId(1)]);
    assert_eq!(ASKS.with(Cell::get), 1);
    // a refused start is asked once too, and nothing later asks again
    ASKS.with(|asks| asks.set(0));
    let _ = program.send(&(), Event::Room(RoomId(2), Some(HallId(9))));
    let _ = program.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(ASKS.with(Cell::get), 1);
    ASKS.with(|asks| asks.set(0));
    let _ = program.send(&(), Event::RestoreRoom(RoomId(3), None));
    assert_eq!(ASKS.with(Cell::get), 1);
}

#[test]
fn a_child_without_a_parent_lives_on() {
    let mut program = halls_and_rooms();
    assert_eq!(program.app().rooms.len(), 4);
    let _ = program.send(&(), Event::CloseHall(HallId(1)));
    let _ = program.send(&(), Event::CloseHall(HallId(2)));
    assert!(program.app().rooms.contains(&RoomId(4)));
    assert_eq!(program.app().rooms.len(), 1);
    assert!(program.audit(&()).is_ok());
}

#[test]
fn lives_while_gets_none_only_when_there_is_no_parent() {
    let mut program = Program::<App>::new();
    let _ = asked();
    let _ = program.send(
        &(),
        Event::Batch(vec![
            Event::Hall(HallId(1)),
            Event::Room(RoomId(1), Some(HallId(1))),
        ]),
    );
    let with_parent = asked();
    assert!(!with_parent.is_empty());
    assert!(with_parent.iter().all(|(_, hall)| *hall), "{with_parent:?}");
    let _ = program.send(&(), Event::Room(RoomId(2), None));
    let without = asked();
    assert!(!without.is_empty());
    assert!(without.iter().all(|(_, hall)| !*hall), "{without:?}");
}

#[test]
fn a_child_ends_in_the_same_sweep_as_its_parent_and_before_it() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(report.removed::<Room>(), [RoomId(2), RoomId(1)]);
    assert_eq!(report.removed::<Hall>(), [HallId(1)]);
    // children go before the parent: the room type needs the hall type
    assert_eq!(
        report.out,
        [
            Output::Left("Room", 2),
            Output::Left("Room", 1),
            Output::Left("Hall", 1)
        ]
    );
    // nothing else is sent: the machines are gone after this one round
    assert!(program.app().rooms.get(&RoomId(1)).is_none());
    assert!(program.audit(&()).is_ok());
}

#[test]
fn three_levels_end_in_one_sweep_deepest_first() {
    let mut program = halls_and_rooms();
    let _ = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(program.app().shelves.len(), 1);
    let report = program.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(report.removed::<Shelf>(), [ShelfId(1)]);
    assert_eq!(
        report.out,
        [
            Output::Left("Shelf", 1),
            Output::Left("Room", 2),
            Output::Left("Room", 1),
            Output::Left("Hall", 1)
        ]
    );
    assert!(program.app().shelves.is_empty());
}

#[test]
fn a_child_is_refused_at_start_when_its_named_parent_is_not_there() {
    let mut program = Program::<App>::new();
    let report = program.send(&(), Event::Room(RoomId(1), Some(HallId(9))));
    assert_eq!(
        report.refused::<Room>(),
        [(RoomId(1), Refused::Start(StartRefusal::ParentMissing))]
    );
    assert!(report.added::<Room>().is_empty());
    assert!(program.app().rooms.is_empty());
}

#[test]
fn a_parent_that_was_just_removed_is_not_a_parent() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::CloseHall(HallId(2)));
    assert_eq!(report.removed::<Hall>(), [HallId(2)]);
    let report = program.send(&(), Event::Room(RoomId(5), Some(HallId(2))));
    assert_eq!(
        report.refused::<Room>(),
        [(RoomId(5), Refused::Start(StartRefusal::ParentMissing))]
    );
    // a restore names it anyway, and the sweep ends the room
    let report = program.send(&(), Event::RestoreRoom(RoomId(6), Some(HallId(2))));
    assert_eq!(report.restored::<Room>(), [RoomId(6)]);
    assert_eq!(report.removed::<Room>(), [RoomId(6)]);
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_parent_in_the_same_round_is_there_for_a_spawn_after_it() {
    let mut program = Program::<App>::new();
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Hall(HallId(1)),
            Event::Room(RoomId(1), Some(HallId(1))),
        ]),
    );
    assert_eq!(report.added::<Room>(), [RoomId(1)]);
    // a hall that is started after its room is not there yet
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Room(RoomId(2), Some(HallId(7))),
            Event::Hall(HallId(7)),
        ]),
    );
    assert_eq!(
        report.refused::<Room>(),
        [(RoomId(2), Refused::Start(StartRefusal::ParentMissing))]
    );
}

#[test]
fn children_may_be_restored_before_their_parent() {
    let (program, report) = Program::<App>::restored(&(), |out| {
        App::door(out, Event::RestoreRoom(RoomId(2), Some(HallId(5))));
        App::door(out, Event::RestoreHall(HallId(5)));
    });
    assert_eq!(report.restored::<Room>(), [RoomId(2)]);
    assert!(report.removed::<Room>().is_empty());
    assert!(program.app().rooms.contains(&RoomId(2)));
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_child_restored_without_its_parent_is_ended_by_the_sweep() {
    let (program, report) = Program::<App>::restored(&(), |out| {
        App::door(out, Event::RestoreRoom(RoomId(2), Some(HallId(5))));
        App::door(out, Event::RestoreRoom(RoomId(3), None));
    });
    assert_eq!(report.restored::<Room>(), [RoomId(2), RoomId(3)]);
    assert_eq!(report.added::<Room>(), [RoomId(2), RoomId(3)]);
    assert_eq!(report.removed::<Room>(), [RoomId(2)]);
    assert!(!program.app().rooms.contains(&RoomId(2)));
    assert!(program.app().rooms.contains(&RoomId(3)));
}

#[test]
fn an_edit_cannot_move_a_child_to_another_parent() {
    let mut program = halls_and_rooms();
    // room 1 sits in hall 1; its struct now says hall 2, and room 4 (no parent) says hall 1
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::MoveRoom(RoomId(1), Some(HallId(2))),
            Event::MoveRoom(RoomId(4), Some(HallId(1))),
        ]),
    );
    assert_eq!(report.edited::<Room>(), [RoomId(1), RoomId(4)]);
    // hall 1 goes first, while the hall that room 1 names now is still there
    let report = program.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(report.removed::<Room>(), [RoomId(2), RoomId(1)]);
    let report = program.send(&(), Event::CloseHall(HallId(2)));
    assert_eq!(report.removed::<Room>(), [RoomId(3)]);
    assert!(program.app().rooms.contains(&RoomId(4)));
}

#[test]
fn a_child_writes_to_its_parent() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::Knock(RoomId(3)));
    assert_eq!(report.moved::<Hall>(), [HallId(2)]);
    assert_eq!(report.removed::<Hall>(), [HallId(2)]);
    assert_eq!(report.removed::<Room>(), [RoomId(3)]);
}

#[test]
fn a_child_without_a_parent_follows_its_gone() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::Knock(RoomId(4)));
    assert_eq!(report.ignored::<Hall>(), [(None, "no hall")]);
    assert!(report.moved::<Hall>().is_empty());
}

#[test]
fn a_message_to_a_parent_that_went_in_the_same_round_follows_its_gone() {
    let mut program = halls_and_rooms();
    // the hall is told to close, then the room knocks: the hall is shut by then, and still there
    let report = program.send(
        &(),
        Event::Batch(vec![Event::CloseHall(HallId(1)), Event::Knock(RoomId(1))]),
    );
    assert!(report.ignored::<Hall>().is_empty());
    assert_eq!(report.removed::<Hall>(), [HallId(1)]);
}

#[test]
fn a_cloned_program_keeps_the_links() {
    let program = halls_and_rooms();
    let mut copy = program.clone();
    let report = copy.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(report.removed::<Room>(), [RoomId(2), RoomId(1)]);
    // the first program is as it was, and has its own links
    assert_eq!(program.app().rooms.len(), 4);
    let mut program = program;
    let report = program.send(&(), Event::CloseHall(HallId(2)));
    assert_eq!(report.removed::<Room>(), [RoomId(3)]);
    assert!(program.audit(&()).is_ok());
    assert!(copy.audit(&()).is_ok());
}

#[test]
fn ending_one_parent_asks_only_its_own_children() {
    let mut program = Program::<App>::new();
    let mut events = Vec::new();
    for hall in 1..=200u32 {
        events.push(Event::Hall(HallId(hall)));
        for room in 0..5u32 {
            events.push(Event::Room(RoomId(hall * 10 + room), Some(HallId(hall))));
        }
    }
    let _ = program.send(&(), Event::Batch(events));
    let report = program.send(&(), Event::CloseHall(HallId(7)));
    assert_eq!(report.removed::<Room>().len(), 5);
    assert!(
        report.life_checks <= 12,
        "{} checks for one hall and its five rooms",
        report.life_checks
    );
}

#[test]
fn a_machine_that_may_outlive_its_starter_stays_when_it_goes() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(report.added::<Gift>(), [GiftId(1)]);
    let report = program.send(&(), Event::CloseHall(HallId(1)));
    assert_eq!(report.removed::<Room>(), [RoomId(2), RoomId(1)]);
    assert!(program.app().gifts.contains(&GiftId(1)));
    assert!(program.app().nooks.is_empty());
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_start_with_the_right_parent_and_the_right_id_goes_in() {
    let mut program = halls_and_rooms();
    let report = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(report.added::<Shelf>(), [ShelfId(1)]);
    assert_eq!(report.added::<Nook>(), [RoomId(1)]);
    assert!(report.refused::<Shelf>().is_empty());
}

#[test]
fn a_start_that_names_another_parent_than_its_starter_is_refused() {
    let mut program = halls_and_rooms();
    MISTAKE.with(|mistake| mistake.set(Mistake::NextRoom));
    let report = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(
        report.refused::<Shelf>(),
        [(ShelfId(1), Refused::Start(StartRefusal::NotItsStarter))]
    );
    assert!(program.app().shelves.is_empty());
    MISTAKE.with(|mistake| mistake.set(Mistake::None));
}

#[test]
fn a_start_that_names_no_parent_is_refused() {
    let mut program = halls_and_rooms();
    MISTAKE.with(|mistake| mistake.set(Mistake::NoParent));
    let report = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(
        report.refused::<Shelf>(),
        [(ShelfId(1), Refused::Start(StartRefusal::NotItsStarter))]
    );
    MISTAKE.with(|mistake| mistake.set(Mistake::None));
}

#[test]
fn a_start_with_another_id_than_its_starter_is_refused_for_same_id() {
    let mut program = halls_and_rooms();
    MISTAKE.with(|mistake| mistake.set(Mistake::NextRoom));
    let report = program.send(&(), Event::Stack(RoomId(1)));
    assert_eq!(
        report.refused::<Nook>(),
        [(RoomId(2), Refused::Start(StartRefusal::NotItsStarter))]
    );
    assert!(program.app().nooks.is_empty());
    // a machine that may outlive its starter is not asked
    assert_eq!(report.added::<Gift>(), [GiftId(1)]);
    MISTAKE.with(|mistake| mistake.set(Mistake::None));
}

#[test]
fn a_restore_is_not_asked_who_started_it() {
    let (program, report) = Program::<App>::restored(&(), |out| {
        App::door(out, Event::RestoreRoom(RoomId(1), None));
    });
    assert!(report.refused::<Room>().is_empty());
    assert!(program.app().rooms.contains(&RoomId(1)));
}

// Random events over halls, rooms and shelves, restores included. The model here knows only the
// rules of the domain and the links it saw when a machine was added; it shares nothing with the
// crate's readers, marking or waking.

struct Xorshift(u64);

impl Xorshift {
    fn below(&mut self, most: u64) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most) as u32
    }
}

fn some_event(random: &mut Xorshift, depth: u32) -> Event {
    let hall = HallId(1 + random.below(3));
    let room = RoomId(1 + random.below(5));
    let maybe_hall = |random: &mut Xorshift| match random.below(4) {
        0 => None,
        _ => Some(HallId(1 + random.below(3))),
    };
    match random.below(if depth == 0 { 14 } else { 12 }) {
        0 | 1 => Event::Hall(hall),
        2..=4 => Event::Room(room, maybe_hall(random)),
        5 => Event::RestoreRoom(room, maybe_hall(random)),
        6 => Event::RestoreHall(hall),
        7 | 8 => Event::CloseHall(hall),
        9 => Event::Knock(room),
        10 => Event::Stack(room),
        11 => Event::Room(room, Some(hall)),
        12 | 13 => Event::MoveRoom(room, maybe_hall(random)),
        _ => unreachable!(),
    }
}

fn some_batch(random: &mut Xorshift) -> Event {
    if random.below(3) == 0 {
        let count = 1 + random.below(4);
        Event::Batch((0..count).map(|_| some_event(random, 1)).collect())
    } else {
        some_event(random, 0)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Standing {
    halls: BTreeSet<u32>,
    rooms: BTreeSet<u32>,
    shelves: BTreeSet<u32>,
}

fn standing(app: &App) -> Standing {
    Standing {
        halls: app.halls.iter().map(|(id, _)| id.0).collect(),
        rooms: app.rooms.iter().map(|(id, _)| id.0).collect(),
        shelves: app.shelves.iter().map(|(id, _)| id.0).collect(),
    }
}

/// The link a room was added with: what the shadow recorded, unless the room was added in this
/// call (then it is a new start and its struct has not been edited).
fn link_of(
    world: &App,
    shadow: &BTreeMap<u32, Option<u32>>,
    added: &[RoomId],
    id: u32,
) -> Option<u32> {
    match shadow.get(&id) {
        Some(link) if !added.contains(&RoomId(id)) => *link,
        _ => world
            .rooms
            .get(&RoomId(id))
            .and_then(|room| room.hall)
            .map(|hall| hall.0),
    }
}

/// A machine by type name and id.
type Who = (&'static str, u32);

fn survivors(world: &App, shadow: &BTreeMap<u32, Option<u32>>, added: &[RoomId]) -> Standing {
    let mut now = standing(world);
    loop {
        let before = now.clone();
        now.halls.retain(|id| {
            world
                .halls
                .get(&HallId(*id))
                .is_some_and(|hall| matches!(hall.machine.get().state(), gate::State::Open(_)))
        });
        let halls = now.halls.clone();
        now.rooms
            .retain(|id| match link_of(world, shadow, added, *id) {
                None => true,
                Some(hall) => halls.contains(&hall),
            });
        let rooms = now.rooms.clone();
        now.shelves.retain(|id| rooms.contains(id));
        if now == before {
            return now;
        }
    }
}

fn run_seed(seed: u64) -> Result<(), String> {
    let mut random = Xorshift(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut program = Program::<App>::new();
    let mut shadow = BTreeMap::new();
    for step in 0..200 {
        let event = some_batch(&mut random);
        let mut snapshot: Option<App> = None;
        let mut mistakes = Vec::new();
        let mut pairs: Vec<(Who, Who)> = Vec::new();
        let report =
            program.send_all_watching(
                &(),
                [event.clone()],
                &mut |moment, app, so_far| match moment {
                    Moment::Item => {}
                    Moment::BeforeSweep => snapshot = Some(app.clone()),
                    Moment::AfterSweep => {
                        let Some(world) = &snapshot else {
                            mistakes.push("a sweep ended that did not start".to_string());
                            return;
                        };
                        let expected = survivors(world, &shadow, so_far.added::<Room>());
                        let found = standing(app);
                        if expected != found {
                            mistakes.push(format!(
                                "a sweep left {found:?} where the rules leave {expected:?}"
                            ));
                        }
                        let before = standing(world);
                        let mut ended = BTreeSet::new();
                        ended.extend(
                            before
                                .halls
                                .difference(&found.halls)
                                .map(|id| ("Hall", *id)),
                        );
                        ended.extend(
                            before
                                .rooms
                                .difference(&found.rooms)
                                .map(|id| ("Room", *id)),
                        );
                        ended.extend(
                            before
                                .shelves
                                .difference(&found.shelves)
                                .map(|id| ("Shelf", *id)),
                        );
                        // each machine that ended with the one it hangs from must go before it
                        for (name, id) in &ended {
                            let parent = match *name {
                                "Room" => link_of(world, &shadow, so_far.added::<Room>(), *id)
                                    .map(|hall| ("Hall", hall)),
                                "Shelf" => Some(("Room", *id)),
                                _ => None,
                            };
                            if let Some(parent) = parent.filter(|parent| ended.contains(parent)) {
                                pairs.push(((*name, *id), parent));
                            }
                        }
                    }
                },
            );
        if let Some(why) = mistakes.first() {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        let order: Vec<Who> = report
            .out
            .iter()
            .map(|Output::Left(name, id)| (*name, *id))
            .collect();
        for (child, parent) in pairs {
            let at = |who: Who| order.iter().position(|left| *left == who);
            if let (Some(child_at), Some(parent_at)) = (at(child), at(parent)) {
                if parent_at < child_at {
                    return Err(format!(
                        "step {step} {event:?}: {child:?} ended after {parent:?}: {order:?}"
                    ));
                }
            }
        }
        if let Err(why) = program.audit(&()) {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        // what the shadow remembers: the link of each room, for as long as it is the same start
        let app = program.app();
        let mut fresh = BTreeMap::new();
        for (id, room) in app.rooms.iter() {
            let link = match shadow.get(&id.0) {
                Some(link) if !report.added::<Room>().contains(id) => *link,
                _ => room.hall.map(|hall| hall.0),
            };
            fresh.insert(id.0, link);
        }
        shadow = fresh;
    }
    Ok(())
}

#[test]
fn random_events_with_parents_leave_exactly_the_machines_the_rules_say() {
    let failing: Vec<String> = (1..=60)
        .filter_map(|seed| {
            run_seed(seed)
                .err()
                .map(|why| format!("seed {seed}: {why}"))
        })
        .collect();
    assert!(failing.is_empty(), "failing seeds:\n{}", failing.join("\n"));
}
