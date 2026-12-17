use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [B];

    transitions {
        [A, B, A] + X => refused(r);
        A + Y => B;
        B + Y => refused(r);
    }
}

fn main() {}
