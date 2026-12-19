use state_graph_wiring::*;

mod room_machine {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Switched;

    state_graph::machine! {
        name: Room;
        refusals: "errors.room";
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

    fn switched(change: &Change<'_>) -> Vec<Switched> {
        match change.new {
            State::On(_) => vec![Switched],
            State::Off(_) => vec![],
        }
    }
}

fn flip() -> room_machine::Input {
    room_machine::Input::Flip(room_machine::Flip)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Id(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BigId(u64);

#[derive(HoldsMachine)]
#[machine(id = BigId)]
struct A {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &BigId, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &BigId, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct B {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for B {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
                out.send_maybe::<SameId<A>>(flip(), Gone::Ignore("gone"));
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(Default, Wiring)]
struct App {
    a: Machines<A>,
    b: Machines<B>,
}

impl Door for App {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, (): ()) {
        let _ = &out;
    }
}

fn main() {}
