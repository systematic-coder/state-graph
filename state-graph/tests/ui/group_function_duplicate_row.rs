use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, C }
    inputs { X, Y }

    start: A;
    final: [C];

    transitions {
        [A, B, A] + X => B | C | refused(r) by pick;
        A + Y => B;
        B + Y => C;
        C + [X, Y] => refused(r);
    }
}

fn pick(_i: &X) -> Result<PickResult, PickRefusal> {
    Ok(PickResult::C(C))
}

fn main() {}
