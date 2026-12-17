use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Books;

#[derive(Clone, Debug, PartialEq)]
pub struct Noted;
#[derive(Clone, Debug, PartialEq)]
pub struct Closed;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    shared: Books;
    reactions {
        note -> Noted;
        close -> Closed;
    }

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
    }
}

fn note(_c: &Change<'_>) -> Vec<Noted> {
    vec![Noted]
}
fn close(_c: &Change<'_>) -> Vec<Closed> {
    vec![]
}

fn handle(effect: Effect) {
    match effect {
        Effect::Noted(_) => {}
    }
}

fn main() {}
