//! The Toggle machine's diagram: stable ids, ordinals, plain labels, and the golden file.

#![allow(clippy::expect_used)]

use state_graph::{machine, Machine};
use state_graph_diagram::{assert_diagram_current, to_diag_json};

machine! {
    name: Toggle;
    refusals: "app.toggle";
    derive: Debug, Clone, PartialEq;

    states { Off, TurningOn, On, TurningOff }
    inputs { Tap, Saved, Failed }

    start: Off;
    final: [];

    transitions {
        Off        + Tap    => TurningOn;
        Off        + Saved  => refused(not_saving);
        Off        + Failed => refused(not_saving);
        TurningOn  + Tap    => refused(busy);
        TurningOn  + Saved  => On;
        TurningOn  + Failed => Off;
        On         + Tap    => TurningOff;
        On         + Saved  => refused(not_saving);
        On         + Failed => refused(not_saving);
        TurningOff + Tap    => refused(busy);
        TurningOff + Saved  => Off;
        TurningOff + Failed => On;
    }
}

/// The text of one edge object, from its key to the closing brace at edge depth.
fn edge_block<'a>(json: &'a str, id: &str) -> &'a str {
    let start = json
        .find(&format!("\"{id}\": {{"))
        .expect("edge id present");
    let rest = &json[start..];
    let end = rest.find("\n      }").unwrap_or(rest.len());
    &rest[..end]
}

#[test]
#[should_panic(expected = "edge id present")]
fn missing_edge_id_fails_the_test() {
    let json = to_diag_json(Toggle::GRAPH);
    let _ = edge_block(&json, "No__Such__edge");
}

#[test]
fn toggle_edges_have_stable_ids() {
    let json = to_diag_json(Toggle::GRAPH);
    assert!(json.contains("\"Off__Tap__TurningOn\""));
    assert!(json.contains("\"TurningOn__Tap__refused\""));
}

#[test]
fn parallel_edges_get_distinct_ordinals() {
    let json = to_diag_json(Toggle::GRAPH);
    // Ordinal 0 is omitted, so the first refusal has no ordinal key.
    assert!(!edge_block(&json, "On__Saved__refused").contains("\"ordinal\""));
    assert!(edge_block(&json, "On__Failed__refused").contains("\"ordinal\": 1"));
}

#[test]
fn labels_are_plain() {
    let json = to_diag_json(Toggle::GRAPH);
    assert!(json.contains("Saved: not_saving"));
    assert!(!json.contains("not\\\\_saving"));
}

#[test]
fn toggle_diagram_is_current() {
    assert_diagram_current::<Toggle>("tests/toggle.diag.json");
}
