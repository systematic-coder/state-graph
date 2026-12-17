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
        Open + Go => Closed by close;
        Closed + Go => refused(done);
    }
}

fn close(_s: &Open, _i: &Go, _books: &mut Books) -> Result<OpenGo, OpenGoRefusal> {
    Ok(OpenGo::Closed(Closed))
}

fn main() {}
