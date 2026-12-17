use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, Unchanged }
    inputs { X }

    start: A;
    final: [Unchanged];

    transitions {
        A + X => Unchanged;
        Unchanged + X => refused(done);
    }
}

fn main() {}
