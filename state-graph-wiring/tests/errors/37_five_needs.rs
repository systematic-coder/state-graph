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
#[machine(id = Id)]
struct A1 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A1 {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct A2 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A2 {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct A3 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A3 {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct A4 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A4 {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct A5 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A5 {
    type Needs = Nothing;
    fn lives_while(&self, _needs: ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(HoldsMachine)]
#[machine(id = Id)]
struct B {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for B {
    type Needs = (SameId<A1>, SameId<A2>, SameId<A3>, SameId<A4>, SameId<A5>);
    fn lives_while(&self, _needs: (&A1, &A2, &A3, &A4, &A5)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &Id, out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {
                let _ = &out;
            }
        }
    }
    fn on_end(&self, _id: &Id, out: &mut Outbox<App, Nothing>) {
        let _ = &out;
    }
}

#[derive(Default, Wiring)]
struct App {
    b: Machines<B>,
    a1: Machines<A1>,
    a2: Machines<A2>,
    a3: Machines<A3>,
    a4: Machines<A4>,
    a5: Machines<A5>,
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
