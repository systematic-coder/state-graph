use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [B];

    transitions {
        A + [X, Nope] => refused(r);
        A + Y => B;
        B + X => refused(r);
        B + Y => refused(r);
    }
}

fn main() {}
