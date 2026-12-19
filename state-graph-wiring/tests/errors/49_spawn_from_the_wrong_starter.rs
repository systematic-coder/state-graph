use state_graph_wiring::*;

mod hall_machine {
    state_graph::machine! {
        name: Hall;
        refusals: "errors.hall";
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HallId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RoomId(u32);

#[derive(HoldsMachine)]
#[machine(id = HallId)]
struct Hall {
    machine: Locked<hall_machine::Hall>,
}

#[derive(HoldsMachine)]
#[machine(id = HallId)]
struct Room {
    machine: Locked<room_machine::Room>,
}

#[derive(Default, Wiring)]
struct App {
    halls: Machines<Hall>,
    rooms: Machines<Room>,
}

impl Door for App {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, (): ()) {
        out.spawn::<Room>(
            HallId(1),
            room_machine::State::Off(room_machine::Off),
            state_graph::NoShared,
            |machine| Room { machine },
        );
    }
}

impl Wired<App> for Hall {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &HallId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Wired<App> for Room {
    type Needs = SameId<Hall>;
    fn lives_while(&self, _: &Hall) -> bool {
        true
    }
    type StartedBy = Hall;
    fn on_effect(&self, _id: &HallId, _out: &mut Outbox<App, Self>, effect: room_machine::Effect) {
        match effect {
            room_machine::Effect::Switched(_) => {}
        }
    }
}

fn main() {}
