use state_graph::machine;

#[derive(Clone)]
pub struct Books;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go, Queue }
    shared: Books;

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
        [A, B] + Queue => same | refused(full) by queue_up;
    }
}

fn queue_up(_s: &A, _i: &Queue, _b: &mut Books) -> Result<(), QueueUpRefusal> {
    Ok(())
}

fn main() {}
