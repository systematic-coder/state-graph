use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, C }
    inputs { X }

    start: A;
    final: [B, C];

    transitions {
        A + X => B;
        B + X => refused(done);
        C + X => refused(done);
    }
}

fn main() {}
