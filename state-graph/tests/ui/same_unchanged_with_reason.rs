use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [];

    transitions {
        [A, B] + X => same | unchanged("not ready") by f;
        A + Y => B;
        B + Y => A;
    }
}

fn main() {}
