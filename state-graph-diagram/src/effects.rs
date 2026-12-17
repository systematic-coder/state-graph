//! The effects file: what each row and target produced when a set of sample states was
//! driven with a set of sample inputs, one step each.
//!
//! Reaction bodies are opaque to the macro, so the effects come from running them. The
//! samples come from the machine's own tests; a row no sample reaches fails the test.

use crate::assert_file_current;
use state_graph::{Change, Graph, Machine, RowUnchanged, Step};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The states and inputs to drive. Names are for messages and the file.
pub struct Samples<M: Machine> {
    states: Vec<(String, M::State, M::Shared)>,
    inputs: Vec<(String, M::Input, M::Given)>,
}

impl<M: Machine> Default for Samples<M> {
    fn default() -> Self {
        Self {
            states: Vec::new(),
            inputs: Vec::new(),
        }
    }
}

impl<M: Machine> Samples<M> {
    pub fn new() -> Self {
        Self::default()
    }

    /// A state with the shared data it carries. Two samples may differ only in shared data.
    pub fn state(mut self, name: &str, state: M::State, shared: M::Shared) -> Self {
        self.states.push((name.to_string(), state, shared));
        self
    }

    /// An input with the given facts it arrives with.
    pub fn input(mut self, name: &str, input: M::Input, given: M::Given) -> Self {
        self.inputs.push((name.to_string(), input, given));
        self
    }
}

/// The effects file of a machine, built from samples.
pub struct EffectsFile<M: Machine> {
    samples: Samples<M>,
}

impl<M: Machine> EffectsFile<M>
where
    M::Shared: PartialEq,
{
    pub fn new(samples: Samples<M>) -> Self {
        Self { samples }
    }

    /// Compares the file at `path` with what the samples produce. A stale or missing
    /// file is rewritten and the test fails; so does any failed rule, and then the file
    /// is not written.
    ///
    /// `path` is relative to the test's working directory, which cargo sets to the crate dir.
    pub fn assert_current(self, path: impl AsRef<Path>) {
        let path = path.as_ref();
        let (text, failures) = self.render();
        if !failures.is_empty() {
            panic!(
                "the effects test failed for {}:\n- {}\n\nthe file would read:\n{text}",
                M::GRAPH.name,
                failures.join("\n- ")
            );
        }
        assert_file_current(path, &text);
    }

    /// The file text and every failure found.
    fn render(&self) -> (String, Vec<String>) {
        let graph = M::GRAPH;
        let seen = self.drive(graph);
        let mut lines = Vec::new();
        let mut failures = Vec::new();
        failures.extend(seen.failures.iter().cloned());
        for (at, row) in graph.rows.iter().enumerate() {
            let label = format!("{} + {}", row.state, row.input);
            let observed = &seen.rows[at];
            let mut row_effects = 0;
            for target in row.targets {
                let samples = observed.moved.get(*target);
                let Some(samples) = samples else {
                    lines.push(format!("{label} -> {target}: UNREACHED"));
                    failures.push(format!(
                        "row `{label}` -> `{target}` was not moved by any sample: add a sample state or input, or delete the row"
                    ));
                    continue;
                };
                // Each different combination one step produced, each effect once, in
                // reaction order. Sorting by reaction position keeps the file independent
                // of the order of the samples.
                let position = |name: &&'static str| {
                    graph
                        .effects
                        .iter()
                        .position(|each| each == name)
                        .unwrap_or(usize::MAX)
                };
                let mut combinations: BTreeSet<Vec<(usize, &'static str)>> = BTreeSet::new();
                for (sample, effects) in samples {
                    row_effects += effects.len();
                    let mut names: Vec<&'static str> = Vec::new();
                    for effect in effects {
                        if !names.contains(effect) {
                            names.push(effect);
                        }
                    }
                    names.sort_by_key(position);
                    combinations.insert(names.iter().map(|name| (position(name), *name)).collect());
                    if let (Some(reason), Some(first)) = (row.no_effects, effects.first()) {
                        failures.push(format!(
                            "row `{label}` is marked no_effects(\"{reason}\") but sample state `{sample}` produced {first}: delete the mark or change the reaction"
                        ));
                    }
                }
                let shown = if combinations.iter().all(Vec::is_empty) {
                    match row.no_effects {
                        Some(reason) => format!("(moved, no effects) no_effects(\"{reason}\")"),
                        None => "(moved, no effects)".to_string(),
                    }
                } else {
                    combinations
                        .iter()
                        .map(|combination| {
                            if combination.is_empty() {
                                "(no effects)".to_string()
                            } else {
                                combination
                                    .iter()
                                    .map(|(_, name)| *name)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" | ")
                };
                lines.push(format!("{label} -> {target}: {shown}"));
            }
            let moved_any = !observed.moved.is_empty();
            if moved_any
                && row_effects == 0
                && row.no_effects.is_none()
                && !graph.reactions.is_empty()
            {
                failures.push(format!(
                    "row `{label}` moved in every sample and caused nothing: add the missing reaction, or mark the row no_effects(\"reason\")"
                ));
            }
            match row.unchanged {
                RowUnchanged::Never if row.targets.is_empty() => {
                    lines.push(format!("{label}: refused only"));
                }
                RowUnchanged::Never => {}
                RowUnchanged::Always(reason) => {
                    lines.push(format!("{label}: unchanged(\"{reason}\")"));
                    if observed.unchanged.is_empty() {
                        failures.push(format!(
                            "row `{label}` is unchanged(\"..\") but no sample reached it, so the guard did not check it: add a sample or delete the row"
                        ));
                    }
                }
                RowUnchanged::Decided => {
                    if observed.unchanged.is_empty() {
                        lines.push(format!("{label} -> unchanged: UNREACHED"));
                        failures.push(format!(
                            "row `{label}` can answer unchanged but no sample reached that answer: add a sample or delete `| unchanged`"
                        ));
                    } else {
                        let mut without: Vec<&'static str> = observed.without.clone();
                        without.sort_by_key(|name| {
                            graph
                                .effects
                                .iter()
                                .position(|each| each == name)
                                .unwrap_or(usize::MAX)
                        });
                        let marker = if without.is_empty() {
                            String::new()
                        } else {
                            format!(", without {}", without.join(", "))
                        };
                        lines.push(format!(
                            "{label} -> unchanged{marker}: {}",
                            observed.unchanged.join(", ")
                        ));
                    }
                }
            }
        }
        let mut text = lines.join("\n");
        text.push('\n');
        (text, failures)
    }

    /// Every sample state with every sample input, one step each.
    fn drive(&self, graph: &Graph) -> Seen {
        let mut seen = Seen {
            rows: graph.rows.iter().map(|_| Observed::default()).collect(),
            failures: Vec::new(),
        };
        for (state_name, state, shared) in &self.samples.states {
            for (input_name, input, given) in &self.samples.inputs {
                let mut working = shared.clone();
                let step = M::transition_with(state, &mut working, input, given);
                let (from, on) = (M::state_name(state), M::input_name(input));
                let Some(at) = graph
                    .rows
                    .iter()
                    .position(|row| row.state == from && row.input == on)
                else {
                    seen.failures.push(format!(
                        "sample `{state_name} + {input_name}` has no row `{from} + {on}` in the graph"
                    ));
                    continue;
                };
                match step {
                    // A refusal reaches nothing: the sample says only that the row can refuse.
                    Step::Refused(_) => {}
                    Step::Unchanged => {
                        // An unchanged answer is no move, so no reaction runs on it. A
                        // reaction that would produce something for a "move" that changed
                        // nothing shows that the row should have been a move.
                        let again = M::react_with(&Change {
                            event: input,
                            old: state,
                            new: state,
                            old_shared: shared,
                            new_shared: M::shared_now(state, shared),
                            given,
                        });
                        match graph.rows[at].unchanged {
                            // The row's function chose `unchanged`, so the reaction need not
                            // choose it again: the file lists what the reactions would have
                            // produced for a move, so a reviewer sees it in the diff.
                            RowUnchanged::Decided => {
                                for effect in &again {
                                    let name = M::effect_name(effect);
                                    if !seen.rows[at].without.contains(&name) {
                                        seen.rows[at].without.push(name);
                                    }
                                }
                            }
                            _ => {
                                if let Some(effect) = again.first() {
                                    let effect = M::effect_name(effect);
                                    let reaction = graph
                                        .effects
                                        .iter()
                                        .position(|each| *each == effect)
                                        .and_then(|at| graph.reactions.get(at))
                                        .copied()
                                        .unwrap_or("?");
                                    let reason = match graph.rows[at].unchanged {
                                        RowUnchanged::Always(reason) => reason,
                                        _ => "",
                                    };
                                    seen.failures.push(format!(
                                        "row `{from} + {on}` is marked unchanged(\"{reason}\"), but reaction `{reaction}` returns {effect} for sample state `{state_name}`: this row moves in that case, so name its state instead"
                                    ));
                                }
                            }
                        }
                        if working != *shared {
                            seen.failures.push(format!(
                                "row `{from} + {on}` answered unchanged for sample `{state_name} + {input_name}` but its function changed shared data: change shared data only when answering with the state"
                            ));
                        }
                        seen.rows[at]
                            .unchanged
                            .push(format!("{state_name} + {input_name}"));
                    }
                    Step::Moved(new) => {
                        let effects = M::react_with(&Change {
                            event: input,
                            old: state,
                            new: &new,
                            old_shared: shared,
                            new_shared: M::shared_now(&new, &working),
                            given,
                        });
                        let names = effects.iter().map(M::effect_name).collect();
                        seen.rows[at]
                            .moved
                            .entry(M::state_name(&new))
                            .or_default()
                            .push((state_name.clone(), names));
                    }
                }
            }
        }
        seen
    }
}

#[derive(Default)]
struct Observed {
    /// Per target: each sample state that moved there and the effect names it produced.
    moved: BTreeMap<&'static str, Vec<(String, Vec<&'static str>)>>,
    /// `state_sample + input_sample` for each sample that came out unchanged.
    unchanged: Vec<String>,
    /// For a row whose function chose `unchanged`: the effects the reactions would have
    /// produced had it been a move.
    without: Vec<&'static str>,
}

struct Seen {
    rows: Vec<Observed>,
    failures: Vec<String>,
}
