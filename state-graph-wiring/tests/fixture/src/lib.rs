//! Holds a machine and its struct away from any app, to prove the derives work from another crate.
use state_graph_wiring::{HoldsMachine, Locked};

pub mod gate {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Opened;

    state_graph::machine! {
        name: Gate;
        refusals: "fixture.gate";
        derive: Debug, Clone, PartialEq;

        states { Shut, Open }
        inputs { Push }
        reactions { opened -> Opened; }
        start: Shut;
        final: [Open];

        transitions {
            Shut + Push => Open;
            Open + Push => unchanged("already open");
        }
    }

    fn opened(change: &Change<'_>) -> Vec<Opened> {
        match change.new {
            State::Open(_) => vec![Opened],
            State::Shut(_) => vec![],
        }
    }
}

#[derive(HoldsMachine)]
#[machine(id = u32)]
pub struct Gate {
    pub machine: Locked<gate::Gate>,
    pub label: String,
}
