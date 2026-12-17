//! Exports a state-graph `Graph` as an archeglyph `.diag.json` (content schema v2).

mod assert;
mod effects;
mod json;

pub use assert::{assert_diagram_current, assert_file_current};
pub use effects::{EffectsFile, Samples};

use json::Value;
use state_graph::{Graph, RowUnchanged};
use std::collections::BTreeMap;

/// The diagram as archeglyph JSON: two-space indent, keys sorted, trailing newline.
pub fn to_diag_json(graph: &Graph) -> String {
    let mut elements = BTreeMap::new();
    for state in graph.states {
        let label = if state.fields.is_empty() {
            state.name.to_string()
        } else {
            format!("{} {{ {} }}", state.name, state.fields.join(", "))
        };
        let mut tags = vec![("kind", "state")];
        if state.name == graph.start {
            tags.push(("start", "true"));
        }
        if graph.finals.contains(&state.name) {
            tags.push(("final", "true"));
        }
        elements.insert(
            state.name.to_string(),
            obj([("label", localized(&label)), ("tags", tags_value(&tags))]),
        );
    }

    let mut edges = BTreeMap::new();
    let mut ordinals: BTreeMap<(&str, &str), u64> = BTreeMap::new();
    for row in graph.rows {
        for target in row.targets {
            let mut tags = vec![("kind", "transition")];
            if let Some(function) = row.function {
                tags.push(("function", function));
            }
            let ordinal = next_ordinal(&mut ordinals, (row.state, *target));
            let id = format!("{}__{}__{}", row.state, row.input, target);
            edges.insert(id, edge(row.state, target, row.input, ordinal, &tags));
        }
        if !row.refusals.is_empty() {
            let label = format!("{}: {}", row.input, row.refusals.join(", "));
            let reasons = row.refusals.join(",");
            let ordinal = next_ordinal(&mut ordinals, (row.state, row.state));
            let id = format!("{}__{}__refused", row.state, row.input);
            let mut tags = vec![("kind", "refused"), ("reasons", reasons.as_str())];
            if let Some(function) = row.function {
                tags.push(("function", function));
            }
            edges.insert(id, edge(row.state, row.state, &label, ordinal, &tags));
        }
        if row.unchanged != RowUnchanged::Never {
            // A self-loop like a refusal: the input is answered and nothing moves.
            let ordinal = next_ordinal(&mut ordinals, (row.state, row.state));
            let id = format!("{}__{}__unchanged", row.state, row.input);
            let mut tags = vec![("kind", "unchanged")];
            let label = match row.unchanged {
                RowUnchanged::Always(reason) => {
                    tags.push(("reason", reason));
                    format!("{}: {reason}", row.input)
                }
                _ => row.input.to_string(),
            };
            if let Some(function) = row.function {
                tags.push(("function", function));
            }
            edges.insert(id, edge(row.state, row.state, &label, ordinal, &tags));
        }
    }

    let root = obj([
        ("schemaVersion", Value::Num(2)),
        ("id", Value::Str(graph.name.to_string())),
        ("title", localized(graph.name)),
        (
            "graph",
            obj([
                ("elements", Value::Obj(elements)),
                ("edges", Value::Obj(edges)),
            ]),
        ),
        (
            "metadata",
            obj([("generator", Value::Str("state-graph-diagram".to_string()))]),
        ),
    ]);
    let mut out = String::new();
    root.write(&mut out, 0);
    out.push('\n');
    out
}

/// Returns the ordinal for the next edge between `pair`, counting from 0 in row order.
fn next_ordinal<'a>(
    ordinals: &mut BTreeMap<(&'a str, &'a str), u64>,
    pair: (&'a str, &'a str),
) -> u64 {
    let slot = ordinals.entry(pair).or_insert(0);
    let ordinal = *slot;
    *slot += 1;
    ordinal
}

fn edge(source: &str, target: &str, label: &str, ordinal: u64, tags: &[(&str, &str)]) -> Value {
    let mut fields = vec![
        ("source", Value::Str(source.to_string())),
        ("target", Value::Str(target.to_string())),
        ("label", localized(label)),
        ("tags", tags_value(tags)),
    ];
    if ordinal > 0 {
        fields.push(("ordinal", Value::Num(ordinal)));
    }
    obj(fields)
}

fn obj(fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Obj(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn tags_value(tags: &[(&str, &str)]) -> Value {
    Value::Obj(
        tags.iter()
            .map(|(key, value)| (key.to_string(), Value::Str(value.to_string())))
            .collect(),
    )
}

/// One English localization entry, as archeglyph expects for labels and titles.
fn localized(source: &str) -> Value {
    Value::Arr(vec![obj([
        ("locale", Value::Str("en".to_string())),
        ("source", Value::Str(source.to_string())),
    ])])
}

#[cfg(test)]
mod tests {
    use super::to_diag_json;
    use state_graph::{Graph, Row, RowUnchanged, StateInfo};

    const STATES: &[StateInfo] = &[
        StateInfo {
            name: "A\"\n",
            fields: &["x: Vec<&'static str>"],
        },
        StateInfo {
            name: "B",
            fields: &[],
        },
    ];
    const ROWS: &[Row] = &[Row {
        state: "A\"\n",
        input: "Go",
        targets: &["B"],
        refusals: &[],
        function: None,
        unchanged: RowUnchanged::Never,
        no_effects: None,
    }];
    const GRAPH: Graph = Graph {
        name: "Quote",
        refusal_namespace: "app.quote",
        states: STATES,
        inputs: &["Go"],
        rows: ROWS,
        start: "A\"\n",
        finals: &["B"],
        acyclic: false,
        reach_final: false,
        shared: None,
        shared_except: &[],
        effects: &[],
        reactions: &[],
        given: &[],
    };

    #[test]
    fn labels_are_json_escaped() {
        let json = to_diag_json(&GRAPH);
        assert!(json.contains("\"A\\\"\\u000a\": {"));
        assert!(json.contains("\"source\": \"A\\\"\\u000a { x: Vec<&'static str> }\""));
    }

    const FN_STATES: &[StateInfo] = &[
        StateInfo {
            name: "A",
            fields: &[],
        },
        StateInfo {
            name: "B",
            fields: &[],
        },
    ];
    const FN_ROWS: &[Row] = &[Row {
        state: "A",
        input: "Go",
        targets: &["B"],
        refusals: &["busy"],
        function: Some("decide"),
        unchanged: RowUnchanged::Never,
        no_effects: None,
    }];
    const FN_GRAPH: Graph = Graph {
        name: "Decide",
        refusal_namespace: "app.decide",
        states: FN_STATES,
        inputs: &["Go"],
        rows: FN_ROWS,
        start: "A",
        finals: &["B"],
        acyclic: false,
        reach_final: false,
        shared: None,
        shared_except: &[],
        effects: &[],
        reactions: &[],
        given: &[],
    };

    #[test]
    fn refusal_edge_of_a_function_row_has_the_function_tag() {
        let json = to_diag_json(&FN_GRAPH);
        // Once on the target edge, once on the refusal self-loop.
        assert_eq!(json.matches("\"function\": \"decide\"").count(), 2);
    }

    #[test]
    fn output_is_deterministic() {
        assert_eq!(to_diag_json(&GRAPH), to_diag_json(&GRAPH));
    }
}
