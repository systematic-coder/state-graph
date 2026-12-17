//! Holds a machine and its struct away from any app, to prove the derives work from another crate.
use state_graph_wiring::{HoldsMachine, Locked};

pub mod gate {
    state_graph::machine! {
        name: Gate;
        refusals: "fixture.gate";
        derive: Debug, Clone, PartialEq;

        states { Shut, Open }
        inputs { Push }
        start: Shut;
        final: [Open];

        transitions {
            Shut + Push => Open;
            Open + Push => unchanged("already open");
        }
    }
}

#[derive(HoldsMachine)]
#[machine(id = u32)]
pub struct Gate {
    pub machine: Locked<gate::Gate>,
}
