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

fn step() {
    let _ = <M as state_graph::Machine>::transition(&State::A(A), &Input::Go(Go));
}

fn main() {}
