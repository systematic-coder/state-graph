use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [B];

    transitions {
        [A, B] + X => refused(r);
        A + Y => B;
    }
}

fn main() {}
