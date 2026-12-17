use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Count;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    given { limit: u32 }
    shared: Count;

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn main() {}
