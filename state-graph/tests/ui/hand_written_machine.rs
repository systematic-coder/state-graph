use core::convert::Infallible;
use state_graph::{Graph, Machine, Step};

struct Hand;

impl Machine for Hand {
    type State = ();
    type Input = ();
    type Refusal = Infallible;

    const GRAPH: &'static Graph = &Graph {
        name: "Hand",
        refusal_namespace: "app.hand",
        states: &[],
        inputs: &[],
        rows: &[],
        start: "",
        finals: &[],
        acyclic: false,
        reach_final: false,
    };

    fn transition(state: (), _input: ()) -> Step<(), Infallible> {
        Step::Moved(state)
    }
}

fn main() {}
