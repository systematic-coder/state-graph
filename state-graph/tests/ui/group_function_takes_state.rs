use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [];

    transitions {
        [A, B] + X => A | B | refused(r) by pick;
        A + Y => B;
        B + Y => A;
    }
}

fn pick(_s: &A, _i: &X) -> Result<PickResult, PickRefusal> {
    Ok(PickResult::A(A))
}

fn main() {}
