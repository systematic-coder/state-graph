use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X }

    start: A;
    final: [B];

    transitions {
        A + X => B | refused(not_x) by pick;
        B + X => refused(done);
    }
}

fn pick(s: A, _i: &X) -> Result<AX, (A, AXRefusal)> {
    Err((s, AXRefusal::Busy))
}

fn main() {}
