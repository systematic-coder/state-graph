//! The diagram of a machine with both forms of `unchanged`: a tagged self-loop each.

#![allow(clippy::expect_used)]

use state_graph::{machine, Machine};
use state_graph_diagram::{assert_diagram_current, to_diag_json};

#[derive(Clone)]
pub struct Counter;

machine! {
    name: Page;
    refusals: "app.page";
    derive: Debug, Clone, PartialEq;

    states { Showing, Gone }
    inputs { Refresh, Close }
    shared: Counter;

    start: Showing;
    final: [Gone];

    transitions {
        Showing + Refresh => Showing | unchanged by update;
        Showing + Close   => Gone;
        Gone    + Refresh => refused(gone) | unchanged by late;
        Gone    + Close   => unchanged("already closed");
    }
}

fn update(
    _s: &Showing,
    _i: &Refresh,
    _counter: &mut Counter,
) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
    Ok(ShowingRefresh::Unchanged)
}

fn late(
    _s: &Gone,
    _i: &Refresh,
    _counter: &mut Counter,
) -> Result<GoneRefresh, GoneRefreshRefusal> {
    Ok(GoneRefresh::Unchanged)
}

#[test]
fn unchanged_rows_are_tagged_self_loops() {
    let json = to_diag_json(Page::GRAPH);
    assert!(json.contains("\"Gone__Close__unchanged\""));
    assert!(json.contains("Close: already closed"));
    assert!(json.contains("\"Showing__Refresh__unchanged\""));
    // The run-time form has no reason, so its label is the input alone.
    assert_eq!(json.matches("\"reason\"").count(), 1);
    assert_eq!(json.matches("\"kind\": \"unchanged\"").count(), 3);
}

#[test]
fn unchanged_diagram_is_current() {
    assert_diagram_current::<Page>("tests/unchanged.diag.json");
}
