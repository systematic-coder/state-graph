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

fn close(_s: &Open, _i: &Go, books: &Books) -> Result<OpenGo, OpenGoRefusal> {
    books.n += 1;
    Ok(OpenGo::Closed(Closed))
}

fn main() {}
