use core::convert::Infallible;
use state_graph::{Change, Graph, Machine, NoEffect, NoGiven, NoShared, Step};

struct Hand;

impl Machine for Hand {
    type State = ();
    type Input = ();
    type Shared = NoShared;
    type Given = NoGiven;
    type Effect = NoEffect;
    type SharedNow<'a>
        = &'a NoShared
    where
        Self: 'a;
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
        shared: None,
        shared_except: &[],
        effects: &[],
        reactions: &[],
        given: &[],
    };

    fn shared_now<'a>(_state: &(), shared: &'a NoShared) -> &'a NoShared
    where
        Self: 'a,
    {
        shared
    }

    fn transition_with(
        _state: &(),
        _shared: &mut NoShared,
        _input: &(),
        _given: &NoGiven,
    ) -> Step<(), Infallible> {
        Step::Unchanged
    }

    fn react_with(_change: &Change<'_, Self>) -> Vec<NoEffect> {
        Vec::new()
    }

    fn refusal_name(refusal: &Infallible) -> &'static str {
        match *refusal {}
    }

    fn state_name(_state: &()) -> &'static str {
        ""
    }

    fn input_name(_input: &()) -> &'static str {
        ""
    }

    fn effect_name(effect: &NoEffect) -> &'static str {
        match *effect {}
    }
}

fn main() {}
