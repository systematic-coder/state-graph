//! Parents that stand second and third in a tuple: one machine with parents of two types, one
//! of them also needed as `Unique`, and a starter that is the last need.

use state_graph::NoShared;
use state_graph_wiring::*;

mod light {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Pressed;
    state_graph::machine! {
        name: Light;
        refusals: "parent_tuples.light";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Press, Shine, Dim }
        reactions { pressed -> Pressed; }
        start: Off;
        final: [];
        transitions {
            Off + Press => same;
            On + Press => same;
            Off + Shine => On;
            On + Shine => unchanged("already on");
            Off + Dim => unchanged("already off");
            On + Dim => Off;
        }
    }
    fn pressed(change: &Change<'_>) -> Vec<Pressed> {
        match change.event {
            Input::Press(_) => vec![Pressed],
            Input::Shine(_) | Input::Dim(_) => vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoardId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PinId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TagId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u32);

#[derive(HoldsMachine)]
#[machine(id = BoardId)]
pub struct Board {
    machine: Locked<light::Light>,
    open: bool,
}
#[derive(HoldsMachine)]
#[machine(id = NoteId)]
pub struct Note {
    machine: Locked<light::Light>,
    open: bool,
}
#[derive(HoldsMachine)]
#[machine(id = PinId)]
pub struct Pin {
    machine: Locked<light::Light>,
    board: Option<BoardId>,
    note: Option<NoteId>,
}
#[derive(HoldsMachine)]
#[machine(id = TagId)]
pub struct Tag {
    machine: Locked<light::Light>,
    board: Option<BoardId>,
}

#[derive(HoldsMachine)]
#[machine(id = ClipId)]
pub struct Clip {
    machine: Locked<light::Light>,
    board: Option<BoardId>,
}

#[derive(Default, Wiring)]
pub struct App {
    pins: Machines<Pin>,
    tags: Machines<Tag>,
    clips: Machines<Clip>,
    notes: Machines<Note>,
    boards: Machines<Board>,
}

impl HasParent<Board> for Pin {
    fn parent_id(&self) -> Option<BoardId> {
        self.board
    }
}
impl HasParent<Note> for Pin {
    fn parent_id(&self) -> Option<NoteId> {
        self.note
    }
}
impl HasParent<Board> for Clip {
    fn parent_id(&self) -> Option<BoardId> {
        self.board
    }
}
impl HasParent<Board> for Tag {
    fn parent_id(&self) -> Option<BoardId> {
        self.board
    }
}

fn off() -> light::State {
    light::State::Off(light::Off)
}
fn shine() -> light::Input {
    light::Input::Shine(light::Shine)
}

impl Wired<App> for Board {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        self.open
    }
    type StartedBy = Outside;
    /// The clip names no board as its parent; it needs the one board there is.
    fn on_effect(&self, id: &BoardId, out: &mut Outbox<App, Self>, _: light::Effect) {
        out.spawn::<Clip>(ClipId(id.0), off(), NoShared, |machine| Clip {
            machine,
            board: None,
        });
    }
}
impl Wired<App> for Clip {
    type StartedBy = Board;
    type Needs = (Parent<Board>, Unique<Board>);
    fn lives_while(&self, _: (Option<&Board>, &Board)) -> bool {
        true
    }
    fn on_effect(&self, _: &ClipId, _: &mut Outbox<App, Self>, _: light::Effect) {}
}
impl Wired<App> for Note {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        self.open
    }
    type StartedBy = Outside;
    /// Pin `n` names board 1 and note `n`; note 9 starts a pin that names a board that is not
    /// there, and note 8 one that names another note than the one that starts it.
    fn on_effect(&self, id: &NoteId, out: &mut Outbox<App, Self>, _: light::Effect) {
        let board = if id.0 == 9 { BoardId(77) } else { BoardId(1) };
        let note = if id.0 == 8 { NoteId(99) } else { *id };
        out.spawn::<Pin>(PinId(id.0), off(), NoShared, move |machine| Pin {
            machine,
            board: Some(board),
            note: Some(note),
        });
    }
}
impl Wired<App> for Pin {
    type StartedBy = Note;
    type Needs = (Unique<Board>, Parent<Board>, Parent<Note>);
    fn lives_while(&self, (_, board, note): (&Board, Option<&Board>, Option<&Note>)) -> bool {
        board.is_some() && note.is_some()
    }
    fn on_effect(&self, _: &PinId, out: &mut Outbox<App, Self>, _: light::Effect) {
        // `Unique` and `Parent` of one type are both in `Needs`, and both can be sent to
        out.send::<Unique<Board>>(shine());
        out.send_maybe::<Parent<Board>>(shine(), Gone::Ignore("no board"));
        out.send_maybe::<Parent<Note>>(shine(), Gone::Ignore("no note"));
    }
}
impl Wired<App> for Tag {
    type StartedBy = Outside;
    type Needs = Parent<Board>;
    fn lives_while(&self, _: Option<&Board>) -> bool {
        true
    }
    fn on_effect(&self, _: &TagId, out: &mut Outbox<App, Self>, _: light::Effect) {
        // only `Parent<Board>` is in `Needs`, so the one board may be missing
        out.send_maybe::<Unique<Board>>(shine(), Gone::Ignore("no board at all"));
    }
}

#[derive(Debug)]
pub enum Event {
    Board(u32),
    Note(u32),
    PressBoard(u32),
    PressNote(u32),
    PressPin(u32),
    Tag(u32, Option<u32>),
    PressTag(u32),
    CloseNote(u32),
    CloseBoard(u32),
}
impl Door for App {
    type Facts = ();
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        let press = || light::Input::Press(light::Press);
        let gone = Gone::Ignore("not there");
        match event {
            Event::Board(id) => out.spawn::<Board>(BoardId(id), off(), NoShared, |machine| Board {
                machine,
                open: true,
            }),
            Event::Note(id) => out.spawn::<Note>(NoteId(id), off(), NoShared, |machine| Note {
                machine,
                open: true,
            }),
            Event::Tag(id, board) => {
                out.spawn::<Tag>(TagId(id), off(), NoShared, move |machine| Tag {
                    machine,
                    board: board.map(BoardId),
                })
            }
            Event::PressBoard(id) => out.send_to::<Board>(BoardId(id), press(), gone),
            Event::PressNote(id) => out.send_to::<Note>(NoteId(id), press(), gone),
            Event::PressPin(id) => out.send_to::<Pin>(PinId(id), press(), gone),
            Event::PressTag(id) => out.send_to::<Tag>(TagId(id), press(), gone),
            Event::CloseNote(id) => out.edit::<Note>(NoteId(id), gone, |note| note.open = false),
            Event::CloseBoard(id) => {
                out.edit::<Board>(BoardId(id), gone, |board| board.open = false)
            }
        }
    }
}

fn pinned() -> Program<App> {
    let mut program = Program::<App>::new();
    let report = program.send_all(
        &(),
        [
            Event::Board(1),
            Event::Note(1),
            Event::Note(2),
            Event::PressNote(1),
            Event::PressNote(2),
        ],
    );
    assert_eq!(report.added::<Pin>(), [PinId(1), PinId(2)]);
    program
}

#[test]
fn a_machine_ends_with_either_of_its_two_parents() {
    let mut program = pinned();
    let report = program.send(&(), Event::CloseNote(1));
    assert_eq!(report.removed::<Pin>(), [PinId(1)]);
    assert!(program.audit(&()).is_ok());
    let report = program.send(&(), Event::CloseBoard(1));
    assert_eq!(report.removed::<Pin>(), [PinId(2)]);
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_parent_that_is_not_the_first_need_must_be_there_at_a_start() {
    let mut program = pinned();
    let report = program.send_all(&(), [Event::Note(9), Event::PressNote(9)]);
    assert_eq!(
        report.refused::<Pin>(),
        [(PinId(9), Refused::Start(StartRefusal::ParentMissing))]
    );
}

#[test]
fn the_starter_that_is_the_last_need_must_be_the_one_named() {
    let mut program = pinned();
    let report = program.send_all(&(), [Event::Note(8), Event::PressNote(8)]);
    assert_eq!(
        report.refused::<Pin>(),
        [(PinId(8), Refused::Start(StartRefusal::NotItsStarter))]
    );
}

#[test]
fn one_need_that_is_the_starter_is_enough() {
    let mut program = pinned();
    let report = program.send(&(), Event::PressBoard(1));
    assert_eq!(report.added::<Clip>(), [ClipId(1)], "{report:?}");
    let report = program.send(&(), Event::CloseBoard(1));
    assert_eq!(report.removed::<Clip>(), [ClipId(1)]);
}

#[test]
fn a_machine_writes_to_each_of_its_parents() {
    let mut program = pinned();
    let report = program.send(&(), Event::PressPin(2));
    assert_eq!(report.moved::<Board>(), [BoardId(1)]);
    assert_eq!(report.moved::<Note>(), [NoteId(2)]);
}

#[test]
fn a_parent_in_needs_does_not_make_unique_needed() {
    let mut program = Program::<App>::new();
    let report = program.send_all(&(), [Event::Tag(1, None), Event::PressTag(1)]);
    assert_eq!(report.ignored::<Board>(), [(None, "no board at all")]);
}

#[test]
fn two_types_with_one_full_name_stop_the_build() {
    use state_graph_wiring::__private::{start_faults, Node};
    let node = |name| Node {
        name,
        needs: [None; 4],
        starter: None,
        outlives: false,
        no_reason: false,
    };
    let nodes = [node("shop::Room"), node("shop::Roof"), node("shop::Room")];
    assert_eq!(start_faults(&nodes), [5, 0, 5]);
}
