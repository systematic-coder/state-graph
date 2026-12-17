use state_graph::machine;

#[derive(Clone, Debug)]
pub struct Handle;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    given { handle: Handle }

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn main() {}
