use state_graph::machine;

machine! {
    name: M;
    refusals: "app";

    states { A, B }
    inputs { X }

    start: A;
    final: [B];

    transitions {
        A + X => B;
        B + X => refused(done);
    }
}

fn main() {}
