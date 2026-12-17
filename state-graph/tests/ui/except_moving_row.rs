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
        Closed + Go => Open;
    }
}

fn main() {}
