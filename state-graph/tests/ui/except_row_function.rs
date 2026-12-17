use state_graph::machine;

#[derive(Clone)]
pub struct Books {
    pub n: u32,
}

machine! {
    name: Gate;
    refusals: "app.gate";

    states { Open, Closed }
    inputs { Go }
    shared: Books except [Closed];

    start: Open;
    final: [Closed];

    transitions {
        Open + Go => Closed;
        Closed + Go => refused(done) by late;
    }
}

fn late(_s: &Closed, _i: &Go, _books: &mut Books) -> Result<ClosedGo, ClosedGoRefusal> {
    Err(ClosedGoRefusal::Done)
}

fn main() {}
