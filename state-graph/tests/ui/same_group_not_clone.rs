use state_graph::machine;

#[derive(Clone)]
pub struct Books;

machine! {
    name: M;
    refusals: "app.m";

    states { A, B { n: u32 } }
    inputs { Go, Queue }
    shared: Books;

    start: A;
    final: [];

    transitions {
        A + Go => B by to_b;
        B + Go => A;
        [A, B] + Queue => same | refused(full) by queue_up;
    }
}

fn queue_up(_i: &Queue, _b: &mut Books) -> Result<(), QueueUpRefusal> {
    Ok(())
}
fn to_b(_s: &A, _i: &Go, _b: &mut Books) -> Result<AGo, AGoRefusal> {
    Ok(AGo::B(B { n: 1 }))
}

fn main() {}
