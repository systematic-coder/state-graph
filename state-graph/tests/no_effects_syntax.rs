//! `no_effects("reason")` marks rows in the graph and changes nothing else.

use state_graph::{machine, Applied, Machine, Running};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Counter {
    pub notes: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saw;

static REACTED: AtomicUsize = AtomicUsize::new(0);

machine! {
    name: Gate;
    refusals: "app.gate";
    derive: Debug, Clone, PartialEq;

    states { Open, Shut }
    inputs { Note, Toggle, Peek, Poke }
    shared: Counter;
    reactions { saw -> Saw; }

    start: Open;
    final: [];

    transitions {
        [Open, Shut] + Note => same by bump no_effects("a note only bumps the counter");
        Open + Toggle => Shut no_effects("closing is silent");
        Shut + Toggle => Open;
        Open + Peek => Open by peek no_effects("peeking is silent");
        Shut + Peek => refused(shut);
        [Open, Shut] + Poke => same;
    }
}

fn bump(_i: &Note, counter: &mut Counter) -> Result<(), BumpRefusal> {
    counter.notes += 1;
    Ok(())
}

fn peek(_s: &Open, _i: &Peek, _c: &mut Counter) -> Result<OpenPeek, OpenPeekRefusal> {
    Ok(OpenPeek::Open(Open))
}

fn saw(_c: &Change<'_>) -> Vec<Saw> {
    REACTED.fetch_add(1, Ordering::SeqCst);
    vec![]
}

fn marked(state: &str, input: &str) -> Option<&'static str> {
    Gate::GRAPH
        .rows
        .iter()
        .find(|row| row.state == state && row.input == input)
        .unwrap_or_else(|| panic!("no row {state} + {input}"))
        .no_effects
}

#[test]
fn a_plain_row_carries_the_reason() {
    assert_eq!(marked("Open", "Toggle"), Some("closing is silent"));
}

#[test]
fn a_function_row_carries_the_reason() {
    assert_eq!(marked("Open", "Peek"), Some("peeking is silent"));
}

#[test]
fn a_same_group_carries_the_reason_on_each_pair() {
    let reason = Some("a note only bumps the counter");
    assert_eq!(marked("Open", "Note"), reason);
    assert_eq!(marked("Shut", "Note"), reason);
}

#[test]
fn other_rows_carry_none() {
    assert_eq!(marked("Shut", "Toggle"), None);
    assert_eq!(marked("Shut", "Peek"), None);
    assert_eq!(marked("Open", "Poke"), None);
    assert_eq!(marked("Shut", "Poke"), None);
}

#[test]
fn reactions_still_run_on_a_marked_row() {
    let mut run = Running::<Gate>::new(State::Open(Open), Counter::default());
    let before = REACTED.load(Ordering::SeqCst);
    assert!(matches!(
        run.apply(&Input::Toggle(Toggle)),
        Applied::Moved { .. }
    ));
    assert_eq!(REACTED.load(Ordering::SeqCst), before + 1);
}
