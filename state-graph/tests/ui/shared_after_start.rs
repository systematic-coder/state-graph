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

    start: A;
    final: [B];
    shared: Books;

    transitions {
        A + X => B;
        B + X => refused(done);
    }
}

fn main() {}
