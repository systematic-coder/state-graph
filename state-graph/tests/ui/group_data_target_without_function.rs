use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B, C { n: u8 } }
    inputs { X, Y }

    start: A;
    final: [C];

    transitions {
        A + Y => B;
        B + Y => refused(no);
        [A, B] + X => C;
        C + [X, Y] => refused(done);
    }
}

fn main() {}
