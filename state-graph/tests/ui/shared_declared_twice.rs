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
    shared: Books;

    start: A;
    final: [B];

    transitions {
        A + X => B;
        B + X => refused(done);
    }
}

fn main() {}
