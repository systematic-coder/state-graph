use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, C }
    inputs { X, Y }

    start: A;
    final: [B, C];

    transitions {
        A + X => B by pick;
        A + Y => C;
        B + X => refused(done);
        B + Y => refused(done);
        C + X => refused(done);
        C + Y => refused(done);
    }
}

fn pick(_s: A, _i: &X) -> Result<AX, (A, AXRefusal)> {
    Ok(AX::C(C))
}

fn main() {}
