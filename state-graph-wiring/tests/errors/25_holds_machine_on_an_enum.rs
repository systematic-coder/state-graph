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
enum Room {
    Lit(Locked<Lamp>),
}

fn main() {}
