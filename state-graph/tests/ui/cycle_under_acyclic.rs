use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, D }
    inputs { X, Y }

    start: A;
    final: [D];
    acyclic;

    transitions {
        A + X => B;
        A + Y => D;
        B + X => A;
        B + Y => D;
        D + X => refused(done);
        D + Y => refused(done);
    }
}

fn main() {}
