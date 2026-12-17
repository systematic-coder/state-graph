use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, PickResult }
    inputs { X, Y }

    start: A;
    final: [];

    transitions {
        [A, B] + X => A | B by pick;
        PickResult + X => refused(r);
        [A, B] + Y => PickResult;
        PickResult + Y => A;
    }
}

fn pick(_i: &X) -> Result<PickResult, PickRefusal> {
    Ok(PickResult::A(A))
}

fn main() {}
