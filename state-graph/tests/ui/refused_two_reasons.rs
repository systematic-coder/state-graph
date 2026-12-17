use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X }

    start: A;
    final: [];

    transitions {
        A + X => B;
        B + X => refused(r, q);
    }
}

fn main() {}
