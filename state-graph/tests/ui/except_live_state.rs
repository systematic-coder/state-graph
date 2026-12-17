use state_graph::machine;

#[derive(Clone)]
pub struct Books {
    pub n: u32,
}

machine! {
    name: Gate;
    refusals: "app.gate";

    states { Open, Busy, Closed }
    inputs { Go }
    shared: Books except [Busy];

    start: Open;
    final: [Closed];

    transitions {
        Open + Go => Busy;
        Busy + Go => Closed;
        Closed + Go => refused(done);
    }
}

fn main() {}
