//! Facts that the host gives with each call: a machine that names `Facts` in `Needs` is asked
//! again at every call, the program never keeps the facts, and a call needs them.
use state_graph_wiring::*;

mod note {
    state_graph::machine! {
        name: Note;
        refusals: "wiring.note";
        derive: Debug, Clone, PartialEq;

        states { Held, Done }
        inputs { Touch }

        start: Held;
        final: [Done];

        transitions {
            Held + Touch => Done;
            Done + Touch => unchanged("already done");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NoteId(u8);

/// What the host knows that no machine holds.
struct Cover {
    covered: bool,
}

#[derive(HoldsMachine)]
#[machine(id = NoteId)]
struct Held {
    machine: Locked<note::Note>,
}

impl Wired<App> for Held {
    type StartedBy = Outside;
    type Needs = Facts;
    fn lives_while(&self, facts: &Cover) -> bool {
        !facts.covered
    }
    fn on_effect(&self, _: &NoteId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

/// Never reads the facts.
#[derive(HoldsMachine)]
#[machine(id = NoteId)]
struct Plain {
    machine: Locked<note::Note>,
}

impl Wired<App> for Plain {
    type StartedBy = Outside;
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    fn on_effect(&self, _: &NoteId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

#[derive(Default, Wiring)]
struct App {
    held: Machines<Held>,
    plain: Machines<Plain>,
}

enum Event {
    Open(NoteId),
    Poke,
}

impl Door for App {
    type Facts = Cover;
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<Self, Outside>, event: Event) {
        match event {
            Event::Open(id) => {
                out.spawn::<Held>(
                    id,
                    note::State::Held(note::Held),
                    state_graph::NoShared,
                    |machine| Held { machine },
                );
                out.spawn::<Plain>(
                    id,
                    note::State::Held(note::Held),
                    state_graph::NoShared,
                    |machine| Plain { machine },
                );
            }
            Event::Poke => {}
        }
    }
}

const OPEN: Cover = Cover { covered: false };
const COVERED: Cover = Cover { covered: true };

#[test]
fn a_machine_ends_on_the_call_whose_facts_say_so_and_not_before() {
    let mut program = Program::<App>::new();
    let _ = program.send(&OPEN, Event::Open(NoteId(1)));
    let report = program.send(&OPEN, Event::Poke);
    assert!(report.removed::<Held>().is_empty());
    let report = program.send(&COVERED, Event::Poke);
    assert_eq!(report.removed::<Held>(), [NoteId(1)]);
    assert_eq!(program.app().held.len(), 0);
}

#[test]
fn settle_asks_again_with_no_event() {
    let mut program = Program::<App>::new();
    let _ = program.send(&OPEN, Event::Open(NoteId(1)));
    let report = program.settle(&COVERED);
    assert_eq!(report.removed::<Held>(), [NoteId(1)]);
}

#[test]
fn the_same_facts_twice_change_nothing() {
    let mut program = Program::<App>::new();
    let _ = program.send(&OPEN, Event::Open(NoteId(1)));
    let first = program.settle(&OPEN);
    let second = program.settle(&OPEN);
    assert!(first.removed::<Held>().is_empty());
    assert!(second.removed::<Held>().is_empty());
    assert_eq!(program.app().held.len(), 1);
}

#[test]
fn a_machine_that_does_not_read_the_facts_is_not_asked_by_them() {
    let mut program = Program::<App>::new();
    let _ = program.send(&OPEN, Event::Open(NoteId(1)));
    let before = program.settle(&OPEN).life_checks;
    // only `Held` reads facts: one machine asked, not two
    assert_eq!(before, 1);
    let _ = program.settle(&COVERED);
    assert_eq!(program.app().plain.len(), 1);
}

#[test]
fn the_program_keeps_no_facts_after_the_call() {
    let mut program = Program::<App>::new();
    let _ = program.send(&COVERED, Event::Open(NoteId(1)));
    // started under covered facts: it ends in that call; a later call with open facts does not
    // bring it back, and nothing remembers that it was covered
    assert_eq!(program.app().held.len(), 0);
    let report = program.settle(&OPEN);
    assert!(report.removed::<Held>().is_empty());
}
