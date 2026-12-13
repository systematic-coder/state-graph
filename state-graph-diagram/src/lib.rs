//! Exports a state-graph `Graph` as an archeglyph `.diag.json` (content schema v2).

mod assert;
mod json;

pub use assert::assert_diagram_current;

use json::Value;
use state_graph::Graph;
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
            obj([
                ("label", localized(&markdown_escape(&label))),
                ("tags", tags_value(&tags)),
            ]),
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
            edges.insert(
                id,
                edge(
                    row.state,
                    target,
                    &markdown_escape(row.input),
                    ordinal,
                    &tags,
                ),
            );
        }
        if !row.refusals.is_empty() {
            let label = format!("{}: {}", row.input, row.refusals.join(", "));
            let reasons = row.refusals.join(",");
            let ordinal = next_ordinal(&mut ordinals, (row.state, row.state));
            let id = format!("{}__{}__refused", row.state, row.input);
            edges.insert(
                id,
                edge(
                    row.state,
                    row.state,
                    &markdown_escape(&label),
                    ordinal,
                    &[("kind", "refused"), ("reasons", reasons.as_str())],
                ),
            );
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

/// Labels are archeglyph markdown: escape `\`, `_` and `*` before JSON escaping.
fn markdown_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '_' | '*') {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::to_diag_json;
    use state_graph::{machine, Machine};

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
        let start = json.find(&format!("\"{id}\": {{")).unwrap_or_default();
        let rest = &json[start..];
        let end = rest.find("\n      }").unwrap_or(rest.len());
        &rest[..end]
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
    fn underscores_escaped_in_labels() {
        let json = to_diag_json(Toggle::GRAPH);
        assert!(json.contains("Saved: not\\\\_saving"));
    }

    #[test]
    fn labels_are_json_escaped() {
        use state_graph::{Graph, StateInfo};
        const STATES: &[StateInfo] = &[StateInfo {
            name: "A\"\n",
            fields: &["x: Vec<&'static str>"],
        }];
        const GRAPH: Graph = Graph {
            name: "Quote",
            refusal_namespace: "app.quote",
            states: STATES,
            inputs: &[],
            rows: &[],
            start: "A\"\n",
            finals: &[],
            acyclic: false,
            reach_final: false,
        };
        let json = to_diag_json(&GRAPH);
        assert!(json.contains("\"A\\\"\\u000a\": {"));
        assert!(json.contains("\"source\": \"A\\\"\\u000a { x: Vec<&'static str> }\""));
    }

    #[test]
    fn output_is_deterministic() {
        assert_eq!(to_diag_json(Toggle::GRAPH), to_diag_json(Toggle::GRAPH));
    }
}
