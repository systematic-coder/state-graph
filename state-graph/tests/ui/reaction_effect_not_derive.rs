use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Books;

pub struct Plain;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    shared: Books;
    reactions {
        note -> Plain;
    }

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn note(_c: &Change<'_>) -> Vec<Plain> {
    vec![]
}

fn main() {}
