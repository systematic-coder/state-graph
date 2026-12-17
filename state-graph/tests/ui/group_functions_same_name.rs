use state_graph::machine;

mod other {
    pub fn queue_up() {}
}

machine! {
    name: M;
    refusals: "app.m";

    states { A, B }
    inputs { Go, Queue, Poke }
    shared: Books;

    start: A;
    final: [];

    transitions {
        A + Go => B;
        B + Go => A;
        [A, B] + Queue => same | refused(full) by queue_up;
        [A, B] + Poke => same | refused(full) by other::queue_up;
    }
}

#[derive(Clone)]
pub struct Books;

fn queue_up(_i: &Queue, _b: &mut Books) -> Result<(), QueueUpRefusal> {
    Ok(())
}

fn main() {}
