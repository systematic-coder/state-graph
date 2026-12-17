use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    given { limit: u32, label: String }

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn build() -> Given {
    Given { limit: 1 }
}

fn main() {}
