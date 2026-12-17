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
        A + Go => B;
        B + Go => A;
    }
}

fn run() {
    let mut running = state_graph::Running::<M>::start(State::A(A));
    running.apply(&Input::Go(Go));
}

fn main() {}
