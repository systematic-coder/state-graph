//! The test domain: a turn that holds calls, and what a call can ask.
use state_graph::NoShared;
use state_graph_wiring::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurnId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CallId(pub u32);

pub mod turn {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    pub struct TurnEnded;

    #[derive(Clone, Debug, PartialEq)]
    pub struct EndedNote;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Noted;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Admit {
        pub id: CallId,
        pub title: String,
        pub parent: Option<CallId>,
    }

    state_graph::machine! {
        name: Turn;
        refusals: "wiring.turn";
        derive: Debug, Clone, PartialEq;

        states { Open, Ending, Closed }
        inputs { End, Close, Note, Request { id: CallId, title: String, parent: Option<CallId> } }
        reactions { turn_ended -> TurnEnded; ended_note -> EndedNote; admit -> Admit; noted -> Noted; }

        start: Open;
        final: [Closed];

        transitions {
            Open + End => Ending;
            Open + Close => refused(not_ending);
            Open + Request => Open;
            Open + Note => Open;
            Ending + Note => Ending;
            Ending + End => unchanged("already ending");
            Ending + Close => Closed;
            Ending + Request => refused(turn_ending);
            Closed + [End, Close, Note, Request] => refused(turn_closed);
        }
    }

    fn turn_ended(change: &Change<'_>) -> Vec<TurnEnded> {
        match (change.old, change.new) {
            (State::Open(_), State::Ending(_)) => vec![TurnEnded],
            _ => vec![],
        }
    }

    fn ended_note(change: &Change<'_>) -> Vec<EndedNote> {
        match (change.old, change.new) {
            (State::Open(_), State::Ending(_)) => vec![EndedNote],
            _ => vec![],
        }
    }

    fn noted(change: &Change<'_>) -> Vec<Noted> {
        match change.event {
            Input::Note(_) => vec![Noted],
            _ => vec![],
        }
    }

    fn admit(change: &Change<'_>) -> Vec<Admit> {
        match change.event {
            Input::Request(request) => vec![Admit {
                id: request.id,
                title: request.title.clone(),
                parent: request.parent,
            }],
            _ => vec![],
        }
    }
}

pub mod call {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Ask;

    state_graph::machine! {
        name: Call;
        refusals: "wiring.call";
        derive: Debug, Clone, PartialEq;

        states { Running, Asking, Finished, Cancelled }
        inputs { NeedApproval, Granted, Finish, Cancel }
        reactions { ask -> Ask; }

        start: Running;
        final: [Finished, Cancelled];

        transitions {
            Running + NeedApproval => Asking;
            Running + Granted => refused(not_asking);
            Running + Finish => Finished;
            Running + Cancel => Cancelled;
            Asking + NeedApproval => refused(already_asking);
            Asking + Granted => Running;
            Asking + Finish => refused(asking);
            Asking + Cancel => Cancelled;
            [Finished, Cancelled] + [NeedApproval, Granted, Finish, Cancel] => unchanged("already over");
        }
    }

    fn ask(change: &Change<'_>) -> Vec<Ask> {
        matches!(change.new, State::Asking(_))
            .then_some(Ask)
            .into_iter()
            .collect()
    }
}

pub mod approval {
    #[derive(Clone, Debug, PartialEq)]
    pub struct CallGoesOn;

    #[derive(Clone, Debug, PartialEq)]
    pub struct CallDenied;

    state_graph::machine! {
        name: Approval;
        refusals: "wiring.approval";
        derive: Debug, Clone, PartialEq;

        states { Asking, Granted, Denied }
        inputs { Yes, No }
        reactions { call_goes_on -> CallGoesOn; call_denied -> CallDenied; }

        start: Asking;
        final: [Granted, Denied];

        transitions {
            Asking + Yes => Granted;
            Asking + No => Denied;
            [Granted, Denied] + [Yes, No] => refused(already_answered);
        }
    }

    fn call_goes_on(change: &Change<'_>) -> Vec<CallGoesOn> {
        matches!(change.new, State::Granted(_))
            .then_some(CallGoesOn)
            .into_iter()
            .collect()
    }

    fn call_denied(change: &Change<'_>) -> Vec<CallDenied> {
        matches!(change.new, State::Denied(_))
            .then_some(CallDenied)
            .into_iter()
            .collect()
    }
}

pub mod lease {
    state_graph::machine! {
        name: Lease;
        refusals: "wiring.lease";
        derive: Debug, Clone, PartialEq;

        states { Held, Released }
        inputs { Release }

        start: Held;
        final: [Released];

        transitions {
            Held + Release => Released;
            Released + Release => unchanged("already released");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LedgerId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JobId(pub u32);

pub mod job {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Launch;

    state_graph::machine! {
        name: Job;
        refusals: "wiring.job";
        derive: Debug, Clone, PartialEq;

        states { Queued, Waiting, Running, Done }
        inputs { Go, Started, Finish }
        reactions { launch -> Launch; }

        start: Queued;
        final: [Done];

        transitions {
            Queued + Go => Waiting;
            Queued + [Started, Finish] => refused(not_launched);
            Waiting + Started => Running;
            Waiting + [Go, Finish] => refused(not_running);
            Running + Finish => Done;
            Running + [Go, Started] => refused(already_running);
            Done + [Go, Started, Finish] => unchanged("already over");
        }
    }

    fn launch(change: &Change<'_>) -> Vec<Launch> {
        match change.new {
            State::Waiting(_) => vec![Launch],
            _ => vec![],
        }
    }
}

/// Shared data beside a machine's state.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Books {
    pub entries: u32,
}

pub mod ledger {
    use super::*;

    state_graph::machine! {
        name: Ledger;
        refusals: "wiring.ledger";
        derive: Debug, Clone, PartialEq;

        states { Open, Closed }
        inputs { Close, Book }
        shared: Books except [Closed];

        start: Open;
        final: [Closed];

        transitions {
            Open + Close => Closed;
            Open + Book => Open by book;
            Closed + Close => unchanged("already closed");
            Closed + Book => refused(closed);
        }
    }

    fn book(_: &Open, _: &Book, books: &mut Books) -> Result<OpenBook, OpenBookRefusal> {
        books.entries += 1;
        Ok(OpenBook::Open(Open))
    }
}

#[derive(Default, Clone, Wiring)]
pub struct App {
    pub ledgers: Machines<Ledger>,
    pub jobs: Machines<Job>,
    pub turns: Machines<Turn>,
    pub calls: Machines<Call>,
    pub approvals: Machines<Approval>,
    pub leases: Machines<Lease>,
    pub watches: Machines<Watch>,
    // the values are listed before what they read, so the order of the fields is not the order
    // they are worked out in
    pub headline: Computed<Headline>,
    pub idle: Computed<Idle>,
    pub status: Computed<StatusText>,
    pub open_count: Computed<OpenCount>,
    pub title_bytes: Computed<TitleBytes>,
    pub view: ComputedEach<CallView>,
    pub crowd: ComputedEach<Crowd>,
}

thread_local! {
    /// How many times `OpenCount` was worked out, in this test's thread.
    pub static OPEN_COUNT_RUNS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    /// How many times `TitleBytes` was worked out, in this test's thread.
    pub static TITLE_BYTES_RUNS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    /// How many times `CallView` was worked out, for any call, in this test's thread.
    pub static CALL_VIEW_RUNS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// What a row of a list of calls shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub title: String,
    pub open: bool,
    pub asking_for_approval: bool,
}

/// One row for each call: its title, whether it is open, and whether its approval is there.
pub struct CallView;
impl ComputeEach<App> for CallView {
    type Of = Call;
    type Reads = (SameId<Call>, MayBeMissing<SameId<Approval>>);
    type Out = View;
    fn compute(_: &CallId, (call, approval): (&Call, Option<&Approval>)) -> View {
        CALL_VIEW_RUNS.with(|runs| runs.set(runs.get() + 1));
        View {
            title: call.title.clone(),
            open: call.is_open(),
            asking_for_approval: approval.is_some(),
        }
    }
}

/// Whether the call is among more than three open ones, with whether there is a turn: it reads
/// a value and the one turn.
pub struct Crowd;
impl ComputeEach<App> for Crowd {
    type Of = Call;
    type Reads = (Computed<OpenCount>, MayBeMissing<Unique<Turn>>);
    type Out = (CallId, bool, bool);
    fn compute(id: &CallId, (open, turn): (&usize, Option<&Turn>)) -> (CallId, bool, bool) {
        (*id, *open > 3, turn.is_some())
    }
}

/// How many calls are running or asking.
pub struct OpenCount;
impl Compute<App> for OpenCount {
    type Reads = Every<Call>;
    type Out = usize;
    fn compute(calls: &Machines<Call>) -> usize {
        OPEN_COUNT_RUNS.with(|runs| runs.set(runs.get() + 1));
        calls.iter().filter(|(_, call)| call.is_open()).count()
    }
}

/// How many bytes the titles of all calls hold: it reads every call, data included.
pub struct TitleBytes;
impl Compute<App> for TitleBytes {
    type Reads = Every<Call>;
    type Out = usize;
    fn compute(calls: &Machines<Call>) -> usize {
        TITLE_BYTES_RUNS.with(|runs| runs.set(runs.get() + 1));
        calls.iter().map(|(_, call)| call.title.len()).sum()
    }
}

/// Whether no call is open.
pub struct Idle;
impl Compute<App> for Idle {
    type Reads = Computed<OpenCount>;
    type Out = bool;
    fn compute(open: &usize) -> bool {
        *open == 0
    }
}

/// What the turn says, or that there is none.
pub struct StatusText;
impl Compute<App> for StatusText {
    type Reads = MayBeMissing<Unique<Turn>>;
    type Out = String;
    fn compute(turn: Option<&Turn>) -> String {
        match turn {
            None => "no turn".into(),
            Some(turn) => {
                let word = match turn.machine.get().state() {
                    turn::State::Open(_) => "open",
                    turn::State::Ending(_) => "ending",
                    turn::State::Closed(_) => "closed",
                };
                format!("turn {:?} is {word}", turn.name)
            }
        }
    }
}

/// The status and the open calls in one line: it reads two values.
pub struct Headline;
impl Compute<App> for Headline {
    type Reads = (Computed<StatusText>, Computed<OpenCount>);
    type Out = String;
    fn compute((status, open): (&String, &usize)) -> String {
        format!("{status}, {open} open")
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = LedgerId)]
pub struct Ledger {
    pub machine: Locked<ledger::Ledger>,
}

impl Wired<App> for Ledger {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(
        &self,
        _id: &LedgerId,
        _out: &mut Outbox<App, Self>,
        effect: state_graph::NoEffect,
    ) {
        match effect {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = TurnId)]
pub struct Turn {
    pub machine: Locked<turn::Turn>,
    pub name: String,
}

impl Wired<App> for Turn {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        !matches!(self.machine.get().state(), turn::State::Closed(_))
    }

    type StartedBy = Outside;
    fn on_effect(&self, _id: &TurnId, out: &mut Outbox<App, Self>, effect: turn::Effect) {
        match effect {
            turn::Effect::TurnEnded(_) => {
                out.send::<Every<Call>>(call::Input::Cancel(call::Cancel));
                out.emit(Output::Ended);
            }
            turn::Effect::EndedNote(_) => out.emit(Output::Note(7)),
            turn::Effect::Noted(_) => out.emit(Output::Noted),
            turn::Effect::Admit(admit) => {
                out.spawn::<Call>(
                    admit.id,
                    call::State::Running(call::Running),
                    NoShared,
                    move |machine| Call {
                        machine,
                        title: admit.title,
                        parent: admit.parent,
                    },
                );
                out.spawn::<Lease>(
                    admit.id,
                    lease::State::Held(lease::Held),
                    NoShared,
                    |machine| Lease { machine },
                );
            }
        }
    }

    fn on_end(&self, id: &TurnId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Turn", id.0));
    }
}

#[derive(Clone, Debug, HoldsMachine)]
#[machine(id = CallId)]
pub struct Call {
    pub machine: Locked<call::Call>,
    pub title: String,
    pub parent: Option<CallId>,
}

impl Call {
    pub fn is_open(&self) -> bool {
        matches!(
            self.machine.get().state(),
            call::State::Running(_) | call::State::Asking(_)
        )
    }
}

impl Wired<App> for Call {
    type Needs = Unique<Turn>;
    fn lives_while(&self, turn: &Turn) -> bool {
        !matches!(turn.machine.get().state(), turn::State::Closed(_))
    }

    type StartedBy = Turn;
    fn on_effect(&self, id: &CallId, out: &mut Outbox<App, Self>, effect: call::Effect) {
        match effect {
            call::Effect::Ask(_) => out.spawn::<Approval>(
                *id,
                approval::State::Asking(approval::Asking),
                NoShared,
                |machine| Approval { machine },
            ),
        }
    }

    fn on_end(&self, id: &CallId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Call", id.0));
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
pub struct Approval {
    pub machine: Locked<approval::Approval>,
}

impl Wired<App> for Approval {
    type Needs = SameId<Call>;
    fn lives_while(&self, call: &Call) -> bool {
        matches!(self.machine.get().state(), approval::State::Asking(_)) && call.is_open()
    }

    type StartedBy = Call;
    fn on_effect(&self, _id: &CallId, out: &mut Outbox<App, Self>, effect: approval::Effect) {
        match effect {
            approval::Effect::CallGoesOn(_) => {
                out.send::<SameId<Call>>(call::Input::Granted(call::Granted))
            }
            approval::Effect::CallDenied(_) => {
                out.send::<SameId<Call>>(call::Input::Cancel(call::Cancel))
            }
        }
    }

    fn on_end(&self, id: &CallId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Approval", id.0));
        if matches!(self.machine.get().state(), approval::State::Asking(_)) {
            // nobody answered: its call went away
            out.emit(Output::Withdrawn(*id));
            out.send_maybe::<Unique<Turn>>(turn::Input::Note(turn::Note), Gone::Ignore("no turn"));
            // its own last word finds nobody: it is out of the app when this runs
            out.send_to::<Approval>(
                *id,
                approval::Input::No(approval::No),
                Gone::Ignore("the approval was already out of the app"),
            );
            // its call may have ended in the same sweep
            out.send_to::<Call>(
                *id,
                call::Input::Finish(call::Finish),
                Gone::Report(&Missing::Call),
            );
        }
    }
}

thread_local! {
    /// How many times a lease was asked whether it lives, in this test's thread.
    pub static LEASE_ASKED: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
pub struct Lease {
    pub machine: Locked<lease::Lease>,
}

impl Wired<App> for Lease {
    type Needs = (SameId<Call>, Unique<Turn>);
    fn lives_while(&self, (call, turn): (&Call, &Turn)) -> bool {
        LEASE_ASKED.with(|asked| asked.set(asked.get() + 1));
        call.is_open() && !matches!(turn.machine.get().state(), turn::State::Closed(_))
    }

    type StartedBy = Turn;
    fn on_effect(&self, _id: &CallId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }

    fn on_end(&self, id: &CallId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Lease", id.0));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WatchId(pub u32);

/// Lives while any call exists, so it ends one sweep after the last call.
#[derive(Clone, HoldsMachine)]
#[machine(id = WatchId)]
pub struct Watch {
    pub machine: Locked<lease::Lease>,
}

impl Wired<App> for Watch {
    type Needs = Every<Call>;
    fn lives_while(&self, calls: &Machines<Call>) -> bool {
        !calls.is_empty()
    }

    type StartedBy = Outside;
    fn on_effect(
        &self,
        _id: &WatchId,
        _out: &mut Outbox<App, Self>,
        effect: state_graph::NoEffect,
    ) {
        match effect {}
    }

    fn on_end(&self, id: &WatchId, out: &mut Outbox<App, Nothing>) {
        out.emit(Output::Left("Watch", id.0));
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = JobId)]
pub struct Job {
    pub machine: Locked<job::Job>,
    pub handle: Option<u32>,
}

impl Wired<App> for Job {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, id: &JobId, out: &mut Outbox<App, Self>, effect: job::Effect) {
        match effect {
            job::Effect::Launch(_) => out.emit(Output::Start(*id)),
        }
    }
}

/// What the app hands to the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Ended,
    /// A turn was told a last word by something that ended.
    Noted,
    /// An approval was still asking when its call went away.
    Withdrawn(CallId),
    /// A machine of this type ended; written by every `on_end` of the test app.
    Left(&'static str, u32),
    Note(u32),
    Start(JobId),
}

/// Why a message found nobody; the host acts on `code`.
#[derive(Debug)]
pub enum Missing {
    Call,
}

impl Code for Missing {
    fn code(&self) -> &'static str {
        match self {
            Missing::Call => "call_missing",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Begin(TurnId),
    BeginIn(TurnId, turn::State),
    BeginSwapped(TurnId),
    Restore(TurnId, turn::State),
    RestoreCall(CallId, call::State),
    OpenLedger(LedgerId, Books),
    Batch(Vec<Event>),
    Request(TurnId, CallId),
    End(TurnId),
    Finish(CallId),
    FinishOrReport(CallId),
    Grant(CallId),
    Ask(CallId),
    CloseTurn(TurnId),
    Rename(TurnId, String),
    Watch(WatchId),
    Answer(CallId, bool),
    Cancel(CallId),
    CancelAllThenFinish(CallId),
    CancelAll,
    Title(CallId, String),
    PutInAnotherMachine(CallId),
    PutInAnotherStruct(CallId, Call),
    TradeMachines(CallId),
    Say(u32, u32),
    Book(LedgerId),
    NewJob(JobId),
    Launch(JobId),
    Started(JobId, u32),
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
            Event::Request(turn, id) => out.send_to::<Turn>(
                turn,
                turn::Input::Request(turn::Request {
                    id,
                    title: "t".into(),
                    parent: None,
                }),
                Gone::Ignore("no such turn"),
            ),
            Event::End(id) => out.send_to::<Turn>(
                id,
                turn::Input::End(turn::End),
                Gone::Ignore("no such turn"),
            ),
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Ignore("call removed before its retry"),
            ),
            Event::FinishOrReport(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Report(&Missing::Call),
            ),
            Event::CloseTurn(id) => out.send_to::<Turn>(
                id,
                turn::Input::Close(turn::Close),
                Gone::Ignore("no such turn"),
            ),
            Event::Watch(id) => {
                out.spawn::<Watch>(id, lease::State::Held(lease::Held), NoShared, |machine| {
                    Watch { machine }
                })
            }
            Event::Rename(id, name) => {
                out.edit::<Turn>(id, Gone::Ignore("no such turn"), move |turn| {
                    turn.name = name
                })
            }
            Event::Ask(id) => out.send_to::<Call>(
                id,
                call::Input::NeedApproval(call::NeedApproval),
                Gone::Ignore("no such call"),
            ),
            Event::Answer(id, yes) => out.send_to::<Approval>(
                id,
                if yes {
                    approval::Input::Yes(approval::Yes)
                } else {
                    approval::Input::No(approval::No)
                },
                Gone::Ignore("no such approval"),
            ),
            Event::Grant(id) => out.send_to::<Call>(
                id,
                call::Input::Granted(call::Granted),
                Gone::Ignore("no such call"),
            ),
            Event::Cancel(id) => out.send_to::<Call>(
                id,
                call::Input::Cancel(call::Cancel),
                Gone::Ignore("no such call"),
            ),
            Event::CancelAll => out.send::<Every<Call>>(call::Input::Cancel(call::Cancel)),
            Event::CancelAllThenFinish(id) => {
                out.send::<Every<Call>>(call::Input::Cancel(call::Cancel));
                out.send_to::<Call>(
                    id,
                    call::Input::Finish(call::Finish),
                    Gone::Ignore("no such call"),
                );
            }
            Event::Title(id, title) => {
                out.edit::<Call>(id, Gone::Ignore("the call is gone"), move |call| {
                    call.title = title
                })
            }
            Event::PutInAnotherMachine(id) => {
                out.edit::<Call>(id, Gone::Ignore("the call is gone"), |call| {
                    call.machine = Locked::at(call::State::Finished(call::Finished), NoShared)
                })
            }
            Event::PutInAnotherStruct(id, other) => {
                out.edit::<Call>(id, Gone::Ignore("the call is gone"), move |call| {
                    *call = other
                })
            }
            Event::TradeMachines(id) => {
                out.edit::<Call>(id, Gone::Ignore("the call is gone"), |call| {
                    let mut mine = Locked::at(call::State::Finished(call::Finished), NoShared);
                    core::mem::swap(&mut call.machine, &mut mine);
                })
            }
            Event::Say(first, second) => {
                out.emit(Output::Note(first));
                out.emit(Output::Note(second));
            }
            Event::Book(id) => out.send_to::<Ledger>(
                id,
                ledger::Input::Book(ledger::Book),
                Gone::Ignore("no such ledger"),
            ),
            Event::NewJob(id) => {
                out.spawn::<Job>(id, job::State::Queued(job::Queued), NoShared, |machine| {
                    Job {
                        machine,
                        handle: None,
                    }
                })
            }
            Event::Launch(id) => {
                out.send_to::<Job>(id, job::Input::Go(job::Go), Gone::Ignore("no such job"))
            }
            Event::Started(id, handle) => {
                out.edit::<Job>(id, Gone::Ignore("no such job"), move |job| {
                    job.handle = Some(handle)
                });
                out.send_to::<Job>(
                    id,
                    job::Input::Started(job::Started),
                    Gone::Ignore("no such job"),
                );
            }
            Event::Begin(id) => {
                out.spawn::<Turn>(id, turn::State::Open(turn::Open), NoShared, |machine| {
                    Turn {
                        machine,
                        name: String::new(),
                    }
                })
            }
            Event::BeginIn(id, state) => out.spawn::<Turn>(id, state, NoShared, |machine| Turn {
                machine,
                name: String::new(),
            }),
            Event::BeginSwapped(id) => {
                out.spawn::<Turn>(id, turn::State::Open(turn::Open), NoShared, |_| Turn {
                    machine: Locked::at(turn::State::Closed(turn::Closed), NoShared),
                    name: String::new(),
                })
            }
            Event::OpenLedger(id, books) => {
                out.spawn::<Ledger>(id, ledger::State::Open(ledger::Open), books, |machine| {
                    Ledger { machine }
                })
            }
            Event::RestoreCall(id, state) => {
                out.restore::<Call>(id, call_in(state, "restored", None))
            }
            Event::Restore(id, state) => out.restore::<Turn>(
                id,
                Turn {
                    machine: Locked::at(state, NoShared),
                    name: String::new(),
                },
            ),
        }
    }
}

/// A call built in any state, for the tests that need one.
pub fn call_in(state: call::State, title: &str, parent: Option<CallId>) -> Call {
    Call {
        machine: Locked::at(state, NoShared),
        title: title.into(),
        parent,
    }
}
