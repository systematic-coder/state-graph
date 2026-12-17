use state_graph::machine;

#[derive(Clone)]
pub struct Books;

machine! {
    name: M;
    refusals: "app.m";

    states { A, Queue }
    inputs { Go, Enqueue, Up }
    shared: Books;

    start: A;
    final: [];

    transitions {
        A + Go => Queue;
        Queue + Go => A;
        A + Up => refused(x);
        Queue + Up => A by on_up;
        [A, Queue] + Enqueue => same | refused(full) by queue_up;
    }
}

fn on_up(_s: &Queue, _i: &Up, _b: &mut Books) -> Result<QueueUp, QueueUpRefusal> {
    Ok(QueueUp::A(A))
}

fn queue_up(_i: &Enqueue, _b: &mut Books) -> Result<(), QueueUpRefusal> {
    Ok(())
}

fn main() {}
