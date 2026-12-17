use state_graph::machine;

#[derive(Clone)]
struct Books {
    n: u32,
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
        A + X => B;
        B + X => refused(done);
    }
}

fn main() {
    let _ = Books { n: 0 }.n;
}
