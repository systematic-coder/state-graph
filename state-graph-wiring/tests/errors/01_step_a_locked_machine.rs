use state_graph::NoShared;
use state_graph_wiring::*;

state_graph::machine! {
    name: Lamp;
    refusals: "errors.lamp";
    derive: Debug, Clone, PartialEq;

    states { Off, On }
    inputs { Flip }
    start: Off;
    final: [On];

    transitions {
        Off + Flip => On;
        On + Flip => unchanged("already on");
    }
}

#[derive(HoldsMachine)]
#[machine(id = u32)]
struct Room {
    machine: Locked<Lamp>,
}

fn main() {
    let mut room = Room {
        machine: Locked::at(State::Off(Off), NoShared),
    };
    let _ = room.machine_mut().apply(&Input::Flip(Flip));
}
