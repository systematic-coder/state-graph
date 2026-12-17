use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [B];

    transitions {
        [] + X => refused(r);
        A + X => B;
    }
}

fn main() {}
