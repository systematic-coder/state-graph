use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B { n: u8 } }
    inputs { X }

    start: A;
    final: [B];

    transitions {
        A + X => B;
        B + X => refused(done);
    }
}

fn main() {}
