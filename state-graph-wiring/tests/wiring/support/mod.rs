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
        inputs { End, Close, Request { id: CallId, title: String, parent: Option<CallId> } }
        given { open_calls: usize }
        reactions { admit -> Admit; }

        start: Open;
        final: [Closed];

        transitions {
            Open + End => Ending;
            Open + Close => refused(not_ending);
            Open + Request => Open;
            Ending + End => unchanged("already ending");
            Ending + Close => Closed | refused(calls_open) by close_if_idle;
            Ending + Request => refused(turn_ending);
            Closed + [End, Close, Request] => refused(turn_closed);
        }
    }

    fn close_if_idle(
        _: &Ending,
        _: &Close,
        given: &Given,
    ) -> Result<EndingClose, EndingCloseRefusal> {
        if given.open_calls == 0 {
            Ok(EndingClose::Closed(Closed))
        } else {
            Err(EndingCloseRefusal::CallsOpen)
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
    state_graph::machine! {
        name: Approval;
        refusals: "wiring.approval";
        derive: Debug, Clone, PartialEq;

        states { Asking, Granted, Denied }
        inputs { Yes, No }

        start: Asking;
        final: [Granted, Denied];

        transitions {
            Asking + Yes => Granted;
            Asking + No => Denied;
            [Granted, Denied] + [Yes, No] => refused(already_answered);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LedgerId(pub u32);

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
        inputs { Close }
        shared: Books except [Closed];

        start: Open;
        final: [Closed];

        transitions {
            Open + Close => Closed;
            Closed + Close => unchanged("already closed");
        }
    }
}

#[derive(Default, Clone, Wiring)]
pub struct App {
    pub ledgers: Machines<Ledger>,
    pub turns: Machines<Turn>,
    pub calls: Machines<Call>,
    pub approvals: Machines<Approval>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = LedgerId)]
pub struct Ledger {
    pub machine: Locked<ledger::Ledger>,
}

impl Wired<App> for Ledger {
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
}

impl Wired<App> for Turn {
    type StartedBy = Outside;
    fn on_effect(&self, _id: &TurnId, out: &mut Outbox<App, Self>, effect: turn::Effect) {
        match effect {
            turn::Effect::Admit(admit) => out.spawn::<Call>(
                admit.id,
                call::State::Running(call::Running),
                NoShared,
                move |machine| Call {
                    machine,
                    title: admit.title,
                    parent: admit.parent,
                },
            ),
        }
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
pub struct Call {
    pub machine: Locked<call::Call>,
    pub title: String,
    pub parent: Option<CallId>,
}

impl Wired<App> for Call {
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
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
pub struct Approval {
    pub machine: Locked<approval::Approval>,
}

impl Wired<App> for Approval {
    type StartedBy = Call;
    fn on_effect(&self, _id: &CallId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Begin(TurnId),
    BeginIn(TurnId, turn::State),
    BeginSwapped(TurnId),
    Restore(TurnId, turn::State),
    OpenLedger(LedgerId, Books),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Begin(id) => {
                out.spawn::<Turn>(id, turn::State::Open(turn::Open), NoShared, |machine| {
                    Turn { machine }
                })
            }
            Event::BeginIn(id, state) => {
                out.spawn::<Turn>(id, state, NoShared, |machine| Turn { machine })
            }
            Event::BeginSwapped(id) => {
                out.spawn::<Turn>(id, turn::State::Open(turn::Open), NoShared, |_| Turn {
                    machine: Locked::at(turn::State::Closed(turn::Closed), NoShared),
                })
            }
            Event::OpenLedger(id, books) => {
                out.spawn::<Ledger>(id, ledger::State::Open(ledger::Open), books, |machine| {
                    Ledger { machine }
                })
            }
            Event::Restore(id, state) => out.restore::<Turn>(
                id,
                Turn {
                    machine: Locked::at(state, NoShared),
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
