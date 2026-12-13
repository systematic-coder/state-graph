use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X }

    start: A;
    final: [B];

    transitions {
        A + X => B;
        B + X => A;
    }
}

fn main() {}
