use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [];

    transitions {
        [A, B] + X => same | B by pick;
        A + Y => B;
        B + Y => A;
    }
}

fn main() {}
