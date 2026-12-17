use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    given {}

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn main() {}
