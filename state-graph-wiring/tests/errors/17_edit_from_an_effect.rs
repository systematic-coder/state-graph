use state_graph_wiring::*;

state_graph::machine! {
    name: Lamp;
    refusals: "errors.lamp";
    derive: Debug, Clone, PartialEq;

    states { Off, On }
    inputs { Flip }
    reactions { switched -> Switched; }
    start: Off;
    final: [On];

    transitions {
        Off + Flip => On;
        On + Flip => unchanged("already on");
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switched;

fn switched(change: &Change<'_>) -> Vec<Switched> {
    match change.new {
        State::On(_) => vec![Switched],
        State::Off(_) => vec![],
    }
}

#[derive(HoldsMachine)]
#[machine(id = u32)]
struct Room {
    machine: Locked<Lamp>,
}

#[derive(Default, Wiring)]
struct App {
    rooms: Machines<Room>,
}

impl Door for App {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(_out: &mut Outbox<App, Outside>, (): ()) {}
}

impl Wired<App> for Room {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _id: &u32, out: &mut Outbox<App, Self>, effect: Effect) {
        match effect {
            Effect::Switched(_) => out.edit::<Room>(1, Gone::Ignore("no such room"), |_| ()),
        }
    }
}

fn main() {}
