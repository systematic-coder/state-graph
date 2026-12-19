//! The picture file: the text that says what the types of an app say, kept in a committed file.
use state_graph::NoShared;
use state_graph_diagram::assert_file_current;
use state_graph_wiring::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurnId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CallId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteId(pub u32);

pub mod plain {
    state_graph::machine! {
        name: Plain;
        refusals: "wiring.picture";
        derive: Debug, Clone, PartialEq;
        states { Open, Done }
        inputs { Finish }
        start: Open;
        final: [Done];
        transitions {
            Open + Finish => Done;
            Done + Finish => unchanged("already done");
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Out {
    Left(&'static str),
}

/// The app of the picture file. The lease's needs are a parameter, so a twin that forgot one
/// differs in that line only.
macro_rules! picture_app {
    ($name:ident, $lease_needs:ty, $lease_item:ty) => {
        mod $name {
            use super::*;

            #[derive(Clone, HoldsMachine)]
            #[machine(id = TurnId)]
            pub struct Turn {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = CallId)]
            pub struct Call {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = CallId)]
            pub struct Approval {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = CallId)]
            pub struct Lease {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = CallId)]
            pub struct Job {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = TurnId)]
            pub struct Tally {
                pub machine: Locked<plain::Plain>,
            }
            #[derive(Clone, HoldsMachine)]
            #[machine(id = NoteId)]
            pub struct Note {
                pub machine: Locked<plain::Plain>,
                pub call: Option<CallId>,
            }

            #[derive(Default, Clone, Wiring)]
            pub struct App {
                pub turns: Machines<Turn>,
                pub calls: Machines<Call>,
                pub approvals: Machines<Approval>,
                pub leases: Machines<Lease>,
                pub jobs: Machines<Job>,
                pub tallies: Machines<Tally>,
                pub notes: Machines<Note>,
            }

            impl HasParent<Call> for Note {
                fn parent_id(&self) -> Option<CallId> {
                    self.call
                }
            }

            fn gone(machine: &Locked<plain::Plain>) -> bool {
                matches!(machine.get().state(), plain::State::Done(_))
            }

            impl Wired<App> for Turn {
                type Needs = Nothing;
                fn lives_while(&self, (): ()) -> bool {
                    !gone(&self.machine)
                }
                type StartedBy = Outside;
                fn on_effect(
                    &self,
                    _: &TurnId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &TurnId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Turn"));
                }
            }
            impl Wired<App> for Call {
                type Needs = Unique<Turn>;
                fn lives_while(&self, _: &Turn) -> bool {
                    true
                }
                type StartedBy = Turn;
                fn on_effect(
                    &self,
                    _: &CallId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &CallId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Call"));
                }
            }
            impl Wired<App> for Approval {
                type Needs = SameId<Call>;
                fn lives_while(&self, _: &Call) -> bool {
                    true
                }
                type StartedBy = Call;
                fn on_effect(
                    &self,
                    _: &CallId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &CallId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Approval"));
                }
            }
            impl Wired<App> for Lease {
                type Needs = $lease_needs;
                fn lives_while(&self, _: $lease_item) -> bool {
                    true
                }
                type StartedBy = Turn;
                fn on_effect(
                    &self,
                    _: &CallId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &CallId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Lease"));
                }
            }
            impl Wired<App> for Job {
                type Needs = Nothing;
                const MAY_OUTLIVE: Option<&'static str> = Some("the build keeps running");
                fn lives_while(&self, (): ()) -> bool {
                    true
                }
                type StartedBy = Call;
                fn on_effect(
                    &self,
                    _: &CallId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &CallId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Job"));
                }
            }
            impl Wired<App> for Tally {
                type Needs = Every<Call>;
                fn lives_while(&self, calls: &Machines<Call>) -> bool {
                    calls.len() > 0
                }
                type StartedBy = Outside;
                fn on_effect(
                    &self,
                    _: &TurnId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &TurnId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Tally"));
                }
            }
            impl Wired<App> for Note {
                type Needs = Parent<Call>;
                fn lives_while(&self, call: Option<&Call>) -> bool {
                    call.is_some()
                }
                type StartedBy = Call;
                fn on_effect(
                    &self,
                    _: &NoteId,
                    _: &mut Outbox<App, Self>,
                    e: state_graph::NoEffect,
                ) {
                    match e {}
                }
                fn on_end(&self, _: &NoteId, out: &mut Outbox<App, Nothing>) {
                    out.emit(Out::Left("Note"));
                }
            }

            impl Door for App {
                type Facts = ();
                type Event = ();
                type Out = Out;
                fn door(out: &mut Outbox<App, Outside>, (): ()) {
                    out.send_to::<Turn>(
                        TurnId(1),
                        plain::Input::Finish(plain::Finish),
                        Gone::Ignore("no turn"),
                    );
                }
            }

            /// Everything the app has, one of each.
            pub fn everything() -> Program<App> {
                let plain = || Locked::at(plain::State::Open(plain::Open), NoShared);
                let (program, _) = Program::<App>::restored(&(), |out| {
                    out.restore::<Turn>(TurnId(1), Turn { machine: plain() });
                    out.restore::<Call>(CallId(1), Call { machine: plain() });
                    out.restore::<Approval>(CallId(1), Approval { machine: plain() });
                    out.restore::<Lease>(CallId(1), Lease { machine: plain() });
                    out.restore::<Job>(CallId(1), Job { machine: plain() });
                    out.restore::<Tally>(TurnId(1), Tally { machine: plain() });
                    out.restore::<Note>(
                        NoteId(1),
                        Note {
                            machine: plain(),
                            call: Some(CallId(1)),
                        },
                    );
                });
                program
            }
        }
    };
}

picture_app!(
    main_app,
    (SameId<Call>, Unique<Turn>, Every<Call>),
    (&Call, &Turn, &Machines<Call>)
);
picture_app!(forgetful, (SameId<Call>, Unique<Turn>), (&Call, &Turn));

fn text() -> String {
    Program::<main_app::App>::picture().text()
}

#[test]
fn the_picture_is_current() {
    assert_file_current("tests/wiring.txt", &text());
}

#[test]
fn the_text_is_the_same_on_every_run() {
    assert_eq!(text(), text());
}

fn line_of<'a>(text: &'a str, machine: &str) -> &'a str {
    text.lines()
        .find(|line| line.trim_start().starts_with(&format!("{machine} ")))
        .unwrap_or("")
}

#[test]
fn each_kind_of_need_is_shown_as_written() {
    let text = text();
    assert!(line_of(&text, "Turn").contains("needs Nothing"), "{text}");
    assert!(
        line_of(&text, "Call").contains("needs Unique<Turn>"),
        "{text}"
    );
    assert!(
        line_of(&text, "Approval").contains("needs SameId<Call>"),
        "{text}"
    );
    assert!(
        line_of(&text, "Lease").contains("needs (SameId<Call>, Unique<Turn>, Every<Call>)"),
        "{text}"
    );
    assert!(
        line_of(&text, "Tally").contains("needs Every<Call>"),
        "{text}"
    );
    assert!(
        line_of(&text, "Note").contains("needs Parent<Call>"),
        "{text}"
    );
    assert!(line_of(&text, "Call").contains("started by Turn"), "{text}");
    assert!(
        line_of(&text, "Turn").contains("started by Outside"),
        "{text}"
    );
    assert!(line_of(&text, "Note").contains("id NoteId"), "{text}");
    assert!(
        line_of(&text, "Job").contains("may outlive: \"the build keeps running\""),
        "{text}"
    );
    assert!(!line_of(&text, "Call").contains("may outlive"), "{text}");
}

#[test]
fn a_forgotten_needs_entry_changes_exactly_that_machines_line() {
    let whole = text();
    let twin = Program::<forgetful::App>::picture().text();
    let differing: Vec<(&str, &str)> = whole
        .lines()
        .zip(twin.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(whole.lines().count(), twin.lines().count());
    assert_eq!(differing.len(), 1, "{differing:?}");
    // the forgotten entry leaves the order of removal as it was
    let mut again = forgetful::everything();
    assert_eq!(again.send(&(), ()).out.len(), 6);
    let (left, right) = differing
        .iter()
        .find(|(a, _)| a.contains("Lease"))
        .copied()
        .unwrap_or(("", ""));
    assert!(left.contains("Every<Call>"), "{left}");
    assert!(
        right.contains("(SameId<Call>, Unique<Turn>)") && !right.contains("Every"),
        "{right}"
    );
}

fn order_line(text: &str) -> Vec<String> {
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("removed in this order:"))
        .unwrap_or("");
    line.trim_start()
        .trim_start_matches("removed in this order:")
        .split(',')
        .map(|name| name.trim().to_string())
        .collect()
}

#[test]
fn the_order_line_is_the_order_the_sweep_removes_in() {
    let mut program = main_app::everything();
    let report = program.send(&(), ());
    let removed: Vec<String> = report
        .out
        .iter()
        .map(|Out::Left(name)| (*name).to_string())
        .collect();
    assert_eq!(removed.len(), 6, "{removed:?}");
    // the job may outlive its call and stays, so it is in the line and not in the removals
    let line: Vec<String> = order_line(&text())
        .into_iter()
        .filter(|name| name != "Job")
        .collect();
    assert_eq!(line, removed);
    assert!(program.app().jobs.contains(&CallId(1)));
}

#[test]
fn the_text_says_what_it_does_not_show() {
    let text = text();
    let last = text.lines().last().unwrap_or("");
    for word in [
        "lives_while",
        "what is sent to whom",
        "what a door function edits",
        "bodies of functions",
    ] {
        assert!(last.contains(word), "{last}");
    }
}

// Two machine types with one short name are told apart by their paths.
mod left {
    use super::*;
    #[derive(Clone, HoldsMachine)]
    #[machine(id = TurnId)]
    pub struct Thing {
        pub machine: Locked<plain::Plain>,
    }
}
mod right {
    use super::*;
    #[derive(Clone, HoldsMachine)]
    #[machine(id = TurnId)]
    pub struct Thing {
        pub machine: Locked<plain::Plain>,
    }
}

#[derive(Default, Clone, Wiring)]
struct Twins {
    left: Machines<left::Thing>,
    right: Machines<right::Thing>,
}

macro_rules! twin_wiring {
    ($m:ident) => {
        impl Wired<Twins> for $m::Thing {
            type Needs = Nothing;
            fn lives_while(&self, (): ()) -> bool {
                true
            }
            type StartedBy = Outside;
            fn on_effect(&self, _: &TurnId, _: &mut Outbox<Twins, Self>, e: state_graph::NoEffect) {
                match e {}
            }
        }
    };
}
twin_wiring!(left);
twin_wiring!(right);

impl Door for Twins {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(_: &mut Outbox<Twins, Outside>, (): ()) {}
}

#[test]
fn two_machines_with_one_short_name_show_their_paths() {
    let text = Program::<Twins>::picture().text();
    assert!(text.contains("picture::left::Thing"), "{text}");
    assert!(text.contains("picture::right::Thing"), "{text}");
}
