use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X, Y }

    start: A;
    final: [];

    transitions {
        [A, B] + [X, Y] => A | B by pick;
    }
}

fn pick(_i: &X) -> Result<PickResult, PickRefusal> {
    Ok(PickResult::A(A))
}

fn main() {}
