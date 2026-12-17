use state_graph::machine;

#[derive(Clone)]
pub struct Books {
    pub n: u32,
}

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { X }
    shared: Books;

    start: A;
    final: [B];

    transitions {
        A + X => B | refused(no) by f;
        B + X => refused(done);
    }
}

fn f(_s: &A, _i: &X) -> Result<AX, AXRefusal> {
    Err(AXRefusal::No)
}

fn main() {}
