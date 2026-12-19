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
struct A0 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A0 {
    type Needs = SameId<A1>;
    fn lives_while(&self, _needs: &A1) -> bool {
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
struct A1 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A1 {
    type Needs = SameId<A2>;
    fn lives_while(&self, _needs: &A2) -> bool {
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
    type Needs = SameId<A3>;
    fn lives_while(&self, _needs: &A3) -> bool {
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
    type Needs = SameId<A4>;
    fn lives_while(&self, _needs: &A4) -> bool {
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
    type Needs = SameId<A5>;
    fn lives_while(&self, _needs: &A5) -> bool {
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
    type Needs = SameId<A6>;
    fn lives_while(&self, _needs: &A6) -> bool {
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
struct A6 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A6 {
    type Needs = SameId<A7>;
    fn lives_while(&self, _needs: &A7) -> bool {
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
struct A7 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A7 {
    type Needs = SameId<A8>;
    fn lives_while(&self, _needs: &A8) -> bool {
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
struct A8 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A8 {
    type Needs = SameId<A9>;
    fn lives_while(&self, _needs: &A9) -> bool {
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
struct A9 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A9 {
    type Needs = SameId<A10>;
    fn lives_while(&self, _needs: &A10) -> bool {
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
struct A10 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A10 {
    type Needs = SameId<A11>;
    fn lives_while(&self, _needs: &A11) -> bool {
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
struct A11 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A11 {
    type Needs = SameId<A12>;
    fn lives_while(&self, _needs: &A12) -> bool {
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
struct A12 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A12 {
    type Needs = SameId<A13>;
    fn lives_while(&self, _needs: &A13) -> bool {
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
struct A13 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A13 {
    type Needs = SameId<A14>;
    fn lives_while(&self, _needs: &A14) -> bool {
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
struct A14 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A14 {
    type Needs = SameId<A15>;
    fn lives_while(&self, _needs: &A15) -> bool {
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
struct A15 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A15 {
    type Needs = SameId<A16>;
    fn lives_while(&self, _needs: &A16) -> bool {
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
struct A16 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A16 {
    type Needs = SameId<A17>;
    fn lives_while(&self, _needs: &A17) -> bool {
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
struct A17 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A17 {
    type Needs = SameId<A18>;
    fn lives_while(&self, _needs: &A18) -> bool {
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
struct A18 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A18 {
    type Needs = SameId<A19>;
    fn lives_while(&self, _needs: &A19) -> bool {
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
struct A19 {
    machine: Locked<room_machine::Room>,
}

impl Wired<App> for A19 {
    type Needs = SameId<A0>;
    fn lives_while(&self, _needs: &A0) -> bool {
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
    a0: Machines<A0>,
    a1: Machines<A1>,
    a2: Machines<A2>,
    a3: Machines<A3>,
    a4: Machines<A4>,
    a5: Machines<A5>,
    a6: Machines<A6>,
    a7: Machines<A7>,
    a8: Machines<A8>,
    a9: Machines<A9>,
    a10: Machines<A10>,
    a11: Machines<A11>,
    a12: Machines<A12>,
    a13: Machines<A13>,
    a14: Machines<A14>,
    a15: Machines<A15>,
    a16: Machines<A16>,
    a17: Machines<A17>,
    a18: Machines<A18>,
    a19: Machines<A19>,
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
