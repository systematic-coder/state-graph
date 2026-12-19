use state_graph::NoShared;
use state_graph_wiring::*;

mod turn_machine {
    state_graph::machine! {
        name: Turn;
        refusals: "errors.turn";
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TurnId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct JobId(u32);

#[derive(HoldsMachine)]
#[machine(id = TurnId)]
struct Turn {
    machine: Locked<turn_machine::Turn>,
}

#[derive(HoldsMachine)]
#[machine(id = JobId)]
struct Job {
    machine: Locked<turn_machine::Turn>,
}

#[derive(Default, Wiring)]
struct App {
    turns: Machines<Turn>,
    jobs: Machines<Job>,
}

impl Wired<App> for Turn {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &TurnId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Wired<App> for Job {
    type Needs = Nothing;
    const MAY_OUTLIVE: Option<&'static str> = Some("");
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Turn;
    fn on_effect(&self, _: &JobId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Door for App {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, (): ()) {
        out.spawn::<Turn>(
            TurnId(1),
            turn_machine::State::Open(turn_machine::Open),
            NoShared,
            |machine| Turn { machine },
        );
    }
}

fn main() {}
