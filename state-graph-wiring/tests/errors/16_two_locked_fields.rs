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
    left: Locked<Lamp>,
    right: Locked<Lamp>,
}

fn main() {}
