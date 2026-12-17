use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Noted;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    reactions { note -> Noted; }
    given { limit: u32 }

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn note(_c: &Change<'_>) -> Vec<Noted> {
    vec![]
}

fn main() {}
