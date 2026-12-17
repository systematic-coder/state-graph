use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";
    derive: Debug, Clone, PartialEq;

    states { A, B }
    inputs { Go }
    given { limit: u32 }

    start: A;
    final: [];

    transitions {
        A + Go => B by go;
        B + Go => A;
    }
}

fn go(_s: &A, _i: &Go) -> Result<AGo, AGoRefusal> {
    Ok(AGo::B(B))
}

fn main() {}
