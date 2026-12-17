use state_graph::machine;

#[derive(Clone)]
pub struct Books;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go, Queue }
    shared: Books except [B];

    start: A;
    final: [B];

    transitions {
        A + Go => B;
        B + Go => refused(done);
        [A, B] + Queue => same | refused(full) by queue_up;
    }
}

fn queue_up(_i: &Queue, _b: &mut Books) -> Result<(), QueueUpRefusal> {
    Ok(())
}

fn main() {}
