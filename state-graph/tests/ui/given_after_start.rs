use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }

    start: A;
    final: [];
    given { limit: u32 }

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn main() {}
