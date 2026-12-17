//! Graph checks on a parsed `machine!` table. Every failure is collected and
//! returned as one combined `syn::Error`.

use crate::model::{Kind, RowDecl, Table, Unchanged, UNCHANGED_ALONE};
use crate::names::{group_refusal_name, group_result_name, upper_camel};
use proc_macro2::Span;
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Display;
use syn::spanned::Spanned;
use syn::Ident;

/// Names the generated code uses for itself. A state, input or machine name may not be one.
const RESERVED: [&str; 12] = [
    "State",
    "Input",
    "Effect",
    "Change",
    "Shared",
    "Given",
    "Refusal",
    "Step",
    "Machine",
    "Unchanged",
    "same",
    "unchanged",
];

pub fn check(table: &Table) -> Result<(), syn::Error> {
    let mut errors = Errors::default();
    check_names(table, &mut errors);
    check_refusals(table, &mut errors);
    check_rows(table, &mut errors);
    check_group_functions(table, &mut errors);
    check_reactions(table, &mut errors);
    check_given(table, &mut errors);
    check_no_effects(table, &mut errors);
    check_shared(table, &mut errors);
    check_start_and_finals(table, &mut errors);
    check_graph(table, &mut errors);
    errors.finish()
}

/// Collects every failure. The first becomes the error; the rest are combined into it.
#[derive(Default)]
struct Errors(Option<syn::Error>);

impl Errors {
    fn push(&mut self, span: Span, message: impl Display) {
        let error = syn::Error::new(span, message);
        match self.0.take() {
            Some(mut all) => {
                all.combine(error);
                self.0 = Some(all);
            }
            None => self.0 = Some(error),
        }
    }

    fn finish(self) -> Result<(), syn::Error> {
        self.0.map_or(Ok(()), Err)
    }
}

fn declared(kinds: &[Kind], name: &Ident) -> bool {
    kinds.iter().any(|k| k.name == *name)
}

fn index_of(kinds: &[Kind], name: &Ident) -> Option<usize> {
    kinds.iter().position(|k| k.name == *name)
}

fn is_unit(kinds: &[Kind], name: &Ident) -> bool {
    kinds.iter().any(|k| k.name == *name && k.fields.is_empty())
}

fn is_word(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
}

fn valid_namespace(s: &str) -> bool {
    let segments: Vec<&str> = s.split('.').collect();
    segments.len() >= 2 && segments.iter().all(|segment| is_word(segment))
}

/// Every name that is used more than once, each reported once beyond its first use.
fn repeats(idents: &[Ident]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut again = Vec::new();
    for ident in idents {
        let name = ident.to_string();
        if !seen.insert(name.clone()) && !again.contains(&name) {
            again.push(name);
        }
    }
    again
}

fn check_names(table: &Table, errors: &mut Errors) {
    let machine = table.name.to_string();
    let mut seen = BTreeSet::new();
    for kind in table.states.iter().chain(table.inputs.iter()) {
        let name = kind.name.to_string();
        if !seen.insert(name.clone()) {
            errors.push(
                kind.name.span(),
                format!("duplicate name: `{name}` is already a state or input"),
            );
        }
        if RESERVED.contains(&name.as_str()) || name == machine {
            errors.push(
                kind.name.span(),
                format!("reserved name: `{name}` cannot name a state or input"),
            );
        }
        // The diagram writes edge ids as `from__input__target`, so `__` inside a name
        // could make two different edges share an id.
        if name.contains("__") {
            errors.push(
                kind.name.span(),
                format!(
                    "bad name: `{name}` cannot contain `__`, since ids in the diagram use `__` as separator"
                ),
            );
        }
    }
    if RESERVED.contains(&machine.as_str()) {
        errors.push(
            table.name.span(),
            format!("reserved name: `{machine}` cannot name a machine"),
        );
    }

    // A field becomes a Rust identifier in the generated struct, and these four
    // cannot be written as one (they are paths or the keywords `self`/`Self`).
    for kind in table.states.iter().chain(table.inputs.iter()) {
        for field in &kind.fields {
            let name = field.name.to_string();
            if ["self", "Self", "super", "crate"].contains(&name.as_str()) {
                errors.push(
                    field.name.span(),
                    format!(
                        "reserved name: `{name}` cannot name a field of `{}`",
                        kind.name
                    ),
                );
            }
        }
    }

    // Each row with a function generates a result enum and a refusal enum. Those
    // names share one namespace with the states, inputs and reserved names.
    let mut generated: BTreeMap<String, String> = BTreeMap::new();
    for row in table
        .rows
        .iter()
        .filter(|r| r.function.is_some() && r.group_function().is_none())
    {
        let (state, input) = (row.state.to_string(), row.input.to_string());
        let description = format!("row `{state} + {input}`");
        for name in [format!("{state}{input}"), format!("{state}{input}Refusal")] {
            if seen.contains(&name) || RESERVED.contains(&name.as_str()) || name == machine {
                errors.push(
                    row.span,
                    format!(
                        "generated name clash: `{name}` from {description} is already a state, input or reserved name"
                    ),
                );
            } else {
                match generated.get(&name).cloned() {
                    Some(other) => errors.push(
                        row.span,
                        format!("generated name clash: `{name}` from {description} is also made by {other}"),
                    ),
                    None => {
                        generated.insert(name, description.clone());
                    }
                }
            }
        }
    }

    // A group function generates a refusal enum and, unless it can only stay, a result enum,
    // both named after the function.
    let mut by_function: BTreeSet<String> = BTreeSet::new();
    for row in &table.rows {
        let Some(function) = row.group_function() else {
            continue;
        };
        let text = function.to_token_stream().to_string();
        if !by_function.insert(text.clone()) {
            continue;
        }
        let description = format!("function `{text}`");
        let mut names = vec![group_refusal_name(function)];
        if !row.group_function_only_stays() {
            names.push(group_result_name(function));
        }
        for name in names {
            if seen.contains(&name) || RESERVED.contains(&name.as_str()) || name == machine {
                errors.push(
                    function.span(),
                    format!(
                        "generated name clash: `{name}` from {description} is already a state, input or reserved name"
                    ),
                );
            } else {
                match generated.get(&name).cloned() {
                    Some(other) => errors.push(
                        function.span(),
                        format!(
                            "generated name clash: `{name}` from {description} is also made by {other}"
                        ),
                    ),
                    None => {
                        generated.insert(name, description.clone());
                    }
                }
            }
        }
    }
}

/// A given fact is declared once.
fn check_given(table: &Table, errors: &mut Errors) {
    let mut seen = BTreeSet::new();
    for field in &table.given {
        let name = field.name.to_string();
        if !seen.insert(name.clone()) {
            errors.push(
                field.name.span(),
                format!("duplicate given fact: `{name}` is declared twice in `given`"),
            );
        }
    }
}

/// `no_effects` marks a row that moves, in a machine that has reactions.
fn check_no_effects(table: &Table, errors: &mut Errors) {
    for row in table.rows.iter().filter(|row| row.no_effects.is_some()) {
        let (state, input) = (&row.state, &row.input);
        let message = if matches!(row.unchanged, Unchanged::Always(_)) {
            format!("row `{state} + {input}` says `unchanged`, which already causes nothing: delete `no_effects`")
        } else if row.targets.is_empty() && matches!(row.unchanged, Unchanged::Decided) {
            format!("row `{state} + {input}` never moves (it is refused or unchanged), so it cannot cause effects: delete `no_effects`")
        } else if row.targets.is_empty() {
            format!("row `{state} + {input}` is a refusal, which causes nothing and runs no reaction: delete `no_effects`")
        } else if table.reactions.is_empty() {
            format!(
                "row `{state} + {input}` is marked `no_effects` but machine {} lists no reactions: delete the mark",
                table.name
            )
        } else {
            continue;
        };
        errors.push(row.span, message);
    }
}

/// Each reaction has its own function and its own effect type, since the effect type
/// names the variant of the generated `Effect`.
fn check_reactions(table: &Table, errors: &mut Errors) {
    let mut functions: BTreeMap<String, ()> = BTreeMap::new();
    let mut effects: BTreeMap<String, String> = BTreeMap::new();
    for reaction in &table.reactions {
        let function = reaction.function.to_token_stream().to_string();
        let Some(variant) = reaction.variant() else {
            continue;
        };
        let effect = variant.to_string();
        if functions.insert(function.clone(), ()).is_some() {
            errors.push(
                reaction.function.span(),
                format!(
                    "reaction `{function}` is listed twice: a function serves one reaction line"
                ),
            );
        }
        if effect == "Effect" {
            errors.push(
                variant.span(),
                format!(
                    "reaction `{function}` returns a type named `Effect`, which is the name of the generated enum: give it another name"
                ),
            );
        }
        match effects.get(&effect) {
            Some(first) => errors.push(
                variant.span(),
                format!(
                    "reaction `{function}` returns `{effect}`, which reaction `{first}` already returns: give the second its own type"
                ),
            ),
            None => {
                effects.insert(effect, function);
            }
        }
    }
}

/// A group function belongs to one written row or group. One that can only stay needs the
/// machine to declare shared data, since changing it is its only job.
fn check_group_functions(table: &Table, errors: &mut Errors) {
    let mut written_by: BTreeMap<String, usize> = BTreeMap::new();
    let mut described = BTreeSet::new();
    let mut reported = BTreeSet::new();
    for row in &table.rows {
        let Some(function) = row.group_function() else {
            continue;
        };
        let text = function.to_token_stream().to_string();
        match written_by.get(&text) {
            Some(&first) if first != row.written => {
                if reported.insert(row.written) {
                    errors.push(
                        row.span,
                        format!(
                            "function `{text}` is named by two rows or groups: a group function belongs to one group, so give each group its own function"
                        ),
                    );
                }
            }
            Some(_) => {}
            None => {
                written_by.insert(text.clone(), row.written);
            }
        }
        if table.shared.is_none()
            && row.group_function_only_stays()
            && described.insert(row.written)
        {
            let states: Vec<String> = table
                .rows
                .iter()
                .filter(|other| other.written == row.written)
                .map(|other| other.state.to_string())
                .collect();
            let side = match states.as_slice() {
                [one] => one.clone(),
                many => format!("[{}]", many.join(", ")),
            };
            let kind = if states.len() == 1 {
                "row"
            } else {
                "row group"
            };
            errors.push(
                row.span,
                format!(
                    "{kind} `{side} + {} => same by {text}`: machine {} declares no shared data, so `{text}` has nothing to change: remove `by {text}` or declare `shared`",
                    row.input, table.name
                ),
            );
        }
    }
}

fn check_refusals(table: &Table, errors: &mut Errors) {
    let namespace = table.namespace.value();
    if !valid_namespace(&namespace) {
        errors.push(
            table.namespace.span(),
            format!(
                "bad refusal namespace: `{namespace}` needs two or more dot-separated segments of `[a-z][a-z0-9_]*`"
            ),
        );
    }

    let mut raw_seen = BTreeSet::new();
    let mut camel_first: BTreeMap<String, String> = BTreeMap::new();
    for reason in table.rows.iter().flat_map(|row| row.refusals.iter()) {
        let raw = reason.to_string();
        if upper_camel(&raw) == "Self" {
            errors.push(
                reason.span(),
                format!(
                    "bad refusal reason: `{raw}` cannot be a reason, since it would name `Self`"
                ),
            );
        } else if !is_word(&raw) {
            errors.push(
                reason.span(),
                format!("bad refusal reason: `{raw}` must match `[a-z][a-z0-9_]*`"),
            );
        }
        if !raw_seen.insert(raw.clone()) {
            continue;
        }
        let camel = upper_camel(&raw);
        match camel_first.get(&camel).cloned() {
            Some(first) => errors.push(
                reason.span(),
                format!("refusal reasons clash: `{raw}` and `{first}` both become `{camel}`"),
            ),
            None => {
                camel_first.insert(camel, raw);
            }
        }
    }
}

fn check_rows(table: &Table, errors: &mut Errors) {
    let states = &table.states;
    let mut pairs = BTreeSet::new();
    for row in &table.rows {
        let pair = (row.state.to_string(), row.input.to_string());
        if !pairs.insert(pair.clone()) {
            errors.push(
                row.span,
                format!("duplicate row: `{} + {}` is declared twice", pair.0, pair.1),
            );
        }
        if !declared(states, &row.state) {
            errors.push(
                row.state.span(),
                format!("unknown state: `{}` is not declared", row.state),
            );
        }
        if !declared(&table.inputs, &row.input) {
            errors.push(
                row.input.span(),
                format!("unknown input: `{}` is not declared", row.input),
            );
        }
        let mut unknown_target = false;
        for target in &row.targets {
            if !declared(states, target) {
                unknown_target = true;
                errors.push(
                    target.span(),
                    format!("unknown state: `{target}` is not declared"),
                );
            }
        }
        for name in repeats(&row.targets)
            .into_iter()
            .chain(repeats(&row.refusals))
        {
            errors.push(
                row.span,
                format!(
                    "duplicate alternative: `{name}` appears twice in row `{} + {}`",
                    row.state, row.input
                ),
            );
        }
        check_unchanged(row, errors);
        if row.function.is_none()
            && !unknown_target
            && matches!(row.unchanged, Unchanged::Never)
            && !is_plain(row, states)
        {
            errors.push(
                row.span,
                format!(
                    "row needs a function: `{} + {}` has no `by`, so it must go to one unit state or be one refusal",
                    row.state, row.input
                ),
            );
        }
    }

    for state in states {
        for input in &table.inputs {
            let pair = (state.name.to_string(), input.name.to_string());
            if !pairs.contains(&pair) {
                errors.push(
                    state.name.span(),
                    format!("missing row: {} + {}", pair.0, pair.1),
                );
            }
        }
    }
}

/// The two forms of `unchanged`: `unchanged("why")` is a whole row on its own, and a bare
/// `unchanged` is one answer among several that a row function chooses between.
fn check_unchanged(row: &RowDecl, errors: &mut Errors) {
    let alone = row.targets.is_empty() && row.refusals.is_empty();
    match &row.unchanged {
        Unchanged::Never => {}
        Unchanged::Always(_) => {
            if !alone || row.function.is_some() {
                errors.push(row.span, UNCHANGED_ALONE);
            }
        }
        Unchanged::Decided => {
            if alone {
                errors.push(
                    row.span,
                    format!(
                        "row `{} + {}` can only be unchanged: write `=> unchanged(\"why\")`",
                        row.state, row.input
                    ),
                );
            } else if row.function.is_none() {
                errors.push(
                    row.span,
                    "`| unchanged` needs a row function that decides: add `by f`",
                );
            }
        }
    }
}

/// A row with no `by` is plain when it goes to exactly one unit state, or is exactly one refusal.
fn is_plain(row: &RowDecl, states: &[Kind]) -> bool {
    match (row.targets.as_slice(), row.refusals.len()) {
        // `same` stays in the state, rebuilt from the state itself, so it needs no data.
        ([_], 0) if row.same => true,
        ([target], 0) => is_unit(states, target),
        ([], 1) => true,
        _ => false,
    }
}

/// The final states listed in `except` have no shared data: each must be declared and
/// final, and no row may leave one.
fn check_shared(table: &Table, errors: &mut Errors) {
    let Some(shared) = &table.shared else {
        return;
    };
    let machine = &table.name;
    for name in &shared.except {
        if !declared(&table.states, name) {
            errors.push(
                name.span(),
                format!("unknown state: `{name}` in `except` is not declared"),
            );
        } else if !table.finals.contains(name) {
            errors.push(
                name.span(),
                format!(
                    "machine {machine}: `{name}` is not final, so it cannot be listed in `except`: only a final state may have no shared data"
                ),
            );
        }
    }
    for name in repeats(&shared.except) {
        errors.push(
            table.name.span(),
            format!("duplicate state: `{name}` appears twice in `except`"),
        );
    }
    for row in &table.rows {
        let has_no_data = shared.except.contains(&row.state) && table.finals.contains(&row.state);
        if !has_no_data {
            continue;
        }
        if !row.targets.is_empty() {
            errors.push(
                row.span,
                format!(
                    "machine {machine}: a row leaves `{}`, which has no shared data: delete the row or take `{}` out of `except`",
                    row.state, row.state
                ),
            );
        } else if row.function.is_some() {
            // A row function would be handed the shared data the state is declared not to have.
            errors.push(
                row.span,
                format!(
                    "machine {machine}: `{}` has no shared data, so row `{} + {}` cannot use a row function: write `refused(..)` or `unchanged(..)`",
                    row.state, row.state, row.input
                ),
            );
        }
    }
}

fn check_start_and_finals(table: &Table, errors: &mut Errors) {
    if !declared(&table.states, &table.start) {
        errors.push(
            table.start.span(),
            format!("unknown state: start `{}` is not declared", table.start),
        );
    }
    for name in &table.finals {
        if !declared(&table.states, name) {
            errors.push(
                name.span(),
                format!("unknown state: final `{name}` is not declared"),
            );
        }
    }
    if table.reach_final && table.finals.is_empty() {
        errors.push(
            table.name.span(),
            "reach_final needs a final state: `final: []` is empty",
        );
    }
}

/// Every state reachable from `roots` by following `adj`.
fn reach(adj: &[Vec<usize>], roots: &[usize]) -> Vec<bool> {
    let mut seen = vec![false; adj.len()];
    let mut queue = VecDeque::new();
    for &root in roots {
        if let Some(flag) = seen.get_mut(root) {
            if !*flag {
                *flag = true;
                queue.push_back(root);
            }
        }
    }
    while let Some(node) = queue.pop_front() {
        for &next in adj.get(node).map(Vec::as_slice).unwrap_or_default() {
            if !seen[next] {
                seen[next] = true;
                queue.push_back(next);
            }
        }
    }
    seen
}

#[derive(Clone, Copy, PartialEq)]
enum Colour {
    White,
    Grey,
    Black,
}

/// One entry per back edge of a depth-first walk: the states from the re-entered
/// state round to itself.
fn cycles(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut colour = vec![Colour::White; edges.len()];
    let mut found = Vec::new();
    for root in 0..edges.len() {
        if colour[root] != Colour::White {
            continue;
        }
        colour[root] = Colour::Grey;
        // Each entry is (state, index of its next edge to follow).
        let mut path: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&(node, edge)) = path.last() {
            let Some(&next) = edges[node].get(edge) else {
                colour[node] = Colour::Black;
                path.pop();
                continue;
            };
            if let Some(top) = path.last_mut() {
                top.1 += 1;
            }
            match colour[next] {
                Colour::White => {
                    colour[next] = Colour::Grey;
                    path.push((next, 0));
                }
                Colour::Grey => {
                    if let Some(at) = path.iter().position(|&(n, _)| n == next) {
                        let mut cycle: Vec<usize> = path[at..].iter().map(|&(n, _)| n).collect();
                        cycle.push(next);
                        found.push(cycle);
                    }
                }
                Colour::Black => {}
            }
        }
    }
    found
}

fn check_graph(table: &Table, errors: &mut Errors) {
    let states = &table.states;
    let is_final = |name: &Ident| table.finals.contains(name);

    // Declared targets only; refusals are never edges.
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); states.len()];
    for row in &table.rows {
        let Some(from) = index_of(states, &row.state) else {
            continue;
        };
        for target in &row.targets {
            if let (Some(list), Some(to)) = (edges.get_mut(from), index_of(states, target)) {
                list.push(to);
            }
        }
    }

    if let Some(start) = index_of(states, &table.start) {
        let reached = reach(&edges, &[start]);
        for (kind, reached) in states.iter().zip(reached) {
            if !reached {
                errors.push(
                    kind.name.span(),
                    format!(
                        "unreachable state: `{}` cannot be reached from start `{}`",
                        kind.name, table.start
                    ),
                );
            }
        }
    }

    for (index, kind) in states.iter().enumerate() {
        if is_final(&kind.name) {
            continue;
        }
        if !edges[index].iter().any(|&to| to != index) {
            errors.push(
                kind.name.span(),
                format!(
                    "dead end: `{}` is not final and has no row that moves to another state",
                    kind.name
                ),
            );
        }
    }

    for row in &table.rows {
        // A row leaving an `except` state is reported by `check_shared`, with its own advice.
        let except = table
            .shared
            .as_ref()
            .is_some_and(|shared| shared.except.contains(&row.state));
        if is_final(&row.state) && !row.targets.is_empty() && !except {
            errors.push(
                row.span,
                format!(
                    "final state has a way out: row `{} + {}` has a target",
                    row.state, row.input
                ),
            );
        }
    }

    if table.acyclic {
        for cycle in cycles(&edges) {
            let path: Vec<String> = cycle
                .iter()
                .filter_map(|&i| states.get(i))
                .map(|kind| kind.name.to_string())
                .collect();
            errors.push(
                table.name.span(),
                format!("cycle under acyclic: {}", path.join(" -> ")),
            );
        }
    }

    if table.reach_final && !table.finals.is_empty() {
        let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); states.len()];
        for (from, list) in edges.iter().enumerate() {
            for &to in list {
                if let Some(back) = reverse.get_mut(to) {
                    back.push(from);
                }
            }
        }
        let finals: Vec<usize> = states
            .iter()
            .enumerate()
            .filter(|(_, kind)| is_final(&kind.name))
            .map(|(index, _)| index)
            .collect();
        let reaches_final = reach(&reverse, &finals);
        for (kind, ok) in states.iter().zip(reaches_final) {
            if !ok {
                errors.push(
                    kind.name.span(),
                    format!("cannot reach a final state: `{}`", kind.name),
                );
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::parse::tests::toggle;

    /// A machine named `M` with the given lists. Rows are written as `A + X => B;`.
    fn machine(
        states: &str,
        inputs: &str,
        start: &str,
        finals: &str,
        flags: &str,
        rows: &str,
    ) -> Table {
        machine_named("M", states, inputs, start, finals, flags, rows)
    }

    fn machine_named(
        name: &str,
        states: &str,
        inputs: &str,
        start: &str,
        finals: &str,
        flags: &str,
        rows: &str,
    ) -> Table {
        let src = format!(
            "name: {name}; refusals: \"app.m\"; states {{ {states} }} inputs {{ {inputs} }} \
             start: {start}; final: [{finals}]; {flags} transitions {{ {rows} }}"
        );
        syn::parse_str::<Table>(&src).unwrap()
    }

    fn compose_send() -> Table {
        syn::parse_str::<Table>(
            r#"
            name: ComposeSend;
            refusals: "structmux.compose";
            states {
                Idle,
                Editing  { text: String, cursor: usize },
                Sending  { text: String, request: u64 },
                Answered { request: u64 },
            }
            inputs {
                KeyInput    { key: Key },
                SendStarted { request: u64 },
                Answer      { request: u64 },
                Abandoned,
            }
            start: Idle;
            final: [];
            transitions {
                Idle     + KeyInput    => Editing                           by start_editing;
                Idle     + SendStarted => refused(not_editing);
                Idle     + Answer      => refused(no_send);
                Idle     + Abandoned   => refused(no_send);
                Editing  + KeyInput    => Editing | Idle                    by edit;
                Editing  + SendStarted => Sending                           by begin_send;
                Editing  + Answer      => refused(no_send);
                Editing  + Abandoned   => refused(no_send);
                Sending  + KeyInput    => refused(busy);
                Sending  + SendStarted => refused(busy);
                Sending  + Answer      => Answered | refused(stale_answer)  by matches_request;
                Sending  + Abandoned   => Editing                           by back_to_editing;
                Answered + KeyInput    => Editing                           by start_editing_after;
                Answered + SendStarted => refused(not_editing);
                Answered + Answer      => refused(already_answered);
                Answered + Abandoned   => refused(no_send);
            }
            "#,
        )
        .unwrap()
    }

    fn messages(table: &Table) -> Vec<String> {
        match check(table) {
            Ok(()) => Vec::new(),
            Err(error) => error.into_iter().map(|e| e.to_string()).collect(),
        }
    }

    /// Asserts that one of the combined errors starts with `prefix`.
    fn fails_with(table: &Table, prefix: &str) {
        let all = messages(table);
        assert!(
            all.iter().any(|m| m.starts_with(prefix)),
            "wanted an error starting `{prefix}`, got {all:?}"
        );
    }

    fn passes(table: &Table) {
        let all = messages(table);
        assert!(all.is_empty(), "wanted no errors, got {all:?}");
    }

    #[test]
    fn toggle_passes() {
        passes(&toggle());
    }

    #[test]
    fn compose_send_passes() {
        passes(&compose_send());
    }

    #[test]
    fn duplicate_name() {
        fails_with(
            &machine("A, B", "A", "A", "", "", "A + A => B; B + A => B;"),
            "duplicate name",
        );
    }

    #[test]
    fn reserved_name() {
        fails_with(
            &machine(
                "State, B",
                "X",
                "B",
                "",
                "",
                "State + X => B; B + X => State;",
            ),
            "reserved name",
        );
    }

    #[test]
    fn reserved_field_name() {
        for field in ["self", "Self", "super", "crate"] {
            let t = machine(
                &format!("A {{ {field}: u8 }}"),
                "X",
                "A",
                "",
                "",
                "A + X => A by f;",
            );
            fails_with(&t, "reserved name");
        }
    }

    #[test]
    fn double_underscore_in_state_or_input_name() {
        fails_with(
            &machine(
                "A__B, C",
                "X",
                "A__B",
                "",
                "",
                "A__B + X => C; C + X => A__B;",
            ),
            "bad name",
        );
        fails_with(
            &machine("A, C", "X__Y", "A", "", "", "A + X__Y => C; C + X__Y => A;"),
            "bad name",
        );
    }

    #[test]
    fn reserved_machine_name_is_not_a_state() {
        fails_with(
            &machine_named(
                "Toggle",
                "Toggle, B",
                "X",
                "B",
                "",
                "",
                "Toggle + X => B; B + X => B;",
            ),
            "reserved name",
        );
    }

    #[test]
    fn reserved_machine_name() {
        fails_with(
            &machine_named("Step", "A", "X", "A", "", "", "A + X => A;"),
            "reserved name",
        );
    }

    #[test]
    fn generated_name_clash_between_rows() {
        fails_with(
            &machine(
                "A, AB",
                "BC, C",
                "A",
                "",
                "",
                "A + BC => A by f; AB + C => AB by g;",
            ),
            "generated name clash",
        );
    }

    #[test]
    fn generated_name_clash_with_state() {
        fails_with(
            &machine("A, AB", "B", "A", "", "", "A + B => A by f; AB + B => AB;"),
            "generated name clash",
        );
    }

    #[test]
    fn generated_name_clash_with_reserved_name() {
        fails_with(
            &machine(
                "Stat, B",
                "e",
                "B",
                "",
                "",
                "Stat + e => B by f; B + e => B;",
            ),
            "generated name clash",
        );
    }

    #[test]
    fn duplicate_alternative_target() {
        fails_with(
            &machine("A, B", "X", "A", "", "", "A + X => B | B by f; B + X => B;"),
            "duplicate alternative",
        );
    }

    #[test]
    fn duplicate_alternative_reason() {
        fails_with(
            &machine(
                "A",
                "X",
                "A",
                "",
                "",
                "A + X => refused(busy) | refused(busy) by f;",
            ),
            "duplicate alternative",
        );
    }

    #[test]
    fn refusal_reasons_clash() {
        fails_with(
            &machine(
                "A, B",
                "X, Y",
                "A",
                "",
                "",
                "A + X => refused(stale_answer) by f; B + X => refused(stale__answer) by f; \
                 A + Y => B; B + Y => B;",
            ),
            "refusal reasons clash",
        );
    }

    #[test]
    fn bad_refusal_reason() {
        fails_with(
            &machine("A", "X", "A", "", "", "A + X => refused(Busy);"),
            "bad refusal reason",
        );
    }

    #[test]
    fn refusal_reason_self_is_rejected() {
        fails_with(
            &machine("A", "X", "A", "", "", "A + X => refused(self);"),
            "bad refusal reason",
        );
    }

    #[test]
    fn bad_refusal_namespace() {
        for namespace in ["app", "App.toggle", "app..toggle"] {
            let src = format!(
                "name: M; refusals: \"{namespace}\"; states {{ A }} inputs {{ X }} start: A; \
                 final: []; transitions {{ A + X => refused(busy); }}"
            );
            let t = syn::parse_str::<Table>(&src).unwrap();
            fails_with(&t, "bad refusal namespace");
        }
    }

    #[test]
    fn unknown_row_state() {
        fails_with(
            &machine("A", "X", "A", "", "", "Nope + X => A;"),
            "unknown state",
        );
    }

    #[test]
    fn unknown_target() {
        fails_with(
            &machine("A", "X", "A", "", "", "A + X => Nope;"),
            "unknown state",
        );
    }

    #[test]
    fn unknown_input() {
        fails_with(
            &machine("A", "X", "A", "", "", "A + Nope => A;"),
            "unknown input",
        );
    }

    #[test]
    fn duplicate_row() {
        fails_with(
            &machine("A", "X", "A", "", "", "A + X => A; A + X => A;"),
            "duplicate row",
        );
    }

    #[test]
    fn missing_row() {
        let t = machine(
            "A, B",
            "X, Y",
            "A",
            "",
            "",
            "A + X => B; B + X => A; A + Y => B;",
        );
        fails_with(&t, "missing row: B + Y");
    }

    #[test]
    fn missing_rows_all_reported() {
        let t = machine("A, B", "X, Y", "A", "", "", "A + X => B; B + X => A;");
        let missing: Vec<String> = messages(&t)
            .into_iter()
            .filter(|m| m.starts_with("missing row"))
            .collect();
        assert_eq!(missing.len(), 2, "got {missing:?}");
        assert!(
            missing[0].starts_with("missing row: A + Y"),
            "got {missing:?}"
        );
        assert!(
            missing[1].starts_with("missing row: B + Y"),
            "got {missing:?}"
        );
    }

    #[test]
    fn row_needs_function() {
        fails_with(
            &machine(
                "A, B { v: u8 }",
                "X",
                "A",
                "",
                "",
                "A + X => B; B + X => A;",
            ),
            "row needs a function",
        );
    }

    #[test]
    fn unknown_start() {
        fails_with(
            &machine("A", "X", "Nope", "", "", "A + X => A;"),
            "unknown state",
        );
    }

    #[test]
    fn unknown_final() {
        fails_with(
            &machine("A", "X", "A", "Nope", "", "A + X => refused(r);"),
            "unknown state",
        );
    }

    #[test]
    fn reach_final_needs_a_final_state() {
        fails_with(
            &machine("A", "X", "A", "", "reach_final;", "A + X => refused(r);"),
            "reach_final needs a final state",
        );
    }

    #[test]
    fn unreachable_state() {
        fails_with(
            &machine(
                "A, B, C",
                "X",
                "A",
                "C",
                "",
                "A + X => B; B + X => A; C + X => refused(r);",
            ),
            "unreachable state",
        );
    }

    #[test]
    fn dead_end() {
        fails_with(
            &machine(
                "A, B, C",
                "X",
                "A",
                "C",
                "",
                "A + X => B; B + X => refused(r); C + X => refused(r);",
            ),
            "dead end",
        );
    }

    #[test]
    fn unchanged_alternative_adds_no_edge() {
        // B can only answer unchanged, so it has no way out and is a dead end.
        fails_with(
            &machine(
                "A, B",
                "X",
                "A",
                "",
                "",
                "A + X => B; B + X => unchanged(\"quiet\");",
            ),
            "dead end",
        );
        // Next to a target, `| unchanged` keeps the target's edge and adds none.
        passes(&machine(
            "A, B",
            "X",
            "A",
            "B",
            "",
            "A + X => B | unchanged by f; B + X => unchanged(\"quiet\");",
        ));
    }

    #[test]
    fn unchanged_forms_are_checked() {
        let rows = |rows: &str| machine("A, B", "X", "A", "B", "", rows);
        fails_with(
            &rows("A + X => B; B + X => unchanged by f;"),
            "row `B + X` can only be unchanged: write `=> unchanged(\"why\")`",
        );
        fails_with(
            &rows("A + X => B | unchanged; B + X => unchanged(\"quiet\");"),
            "`| unchanged` needs a row function that decides: add `by f`",
        );
        fails_with(
            &rows("A + X => B; B + X => refused(r) | unchanged(\"quiet\");"),
            "`unchanged(\"why\")` is a whole row, with no other answer and no function",
        );
        fails_with(
            &rows("A + X => unchanged(\"quiet\") by f; B + X => refused(r);"),
            "`unchanged(\"why\")` is a whole row, with no other answer and no function",
        );
    }

    #[test]
    fn final_state_has_way_out() {
        fails_with(
            &machine("A, B", "X", "A", "B", "", "A + X => B; B + X => A;"),
            "final state has a way out",
        );
    }

    #[test]
    fn final_self_loop_is_a_way_out() {
        fails_with(
            &machine("A, B", "X", "A", "B", "", "A + X => B; B + X => B by f;"),
            "final state has a way out",
        );
    }

    #[test]
    fn cycle_under_acyclic() {
        let t = machine("A, B", "X", "A", "", "acyclic;", "A + X => B; B + X => A;");
        let all = messages(&t);
        assert!(
            all.iter().any(|m| m == "cycle under acyclic: A -> B -> A"),
            "got {all:?}"
        );
    }

    #[test]
    fn self_loop_fails_under_acyclic() {
        let t = machine("A", "Type", "A", "", "acyclic;", "A + Type => A by f;");
        let all = messages(&t);
        assert!(
            all.iter().any(|m| m == "cycle under acyclic: A -> A"),
            "got {all:?}"
        );
    }

    #[test]
    fn cannot_reach_a_final_state() {
        fails_with(
            &machine(
                "A, B, C",
                "X",
                "A",
                "C",
                "reach_final;",
                "A + X => B; B + X => refused(r); C + X => refused(r);",
            ),
            "cannot reach a final state",
        );
    }

    #[test]
    fn reach_final_passes_when_every_state_reaches_final() {
        passes(&machine(
            "A, B",
            "X",
            "A",
            "B",
            "reach_final;",
            "A + X => B; B + X => refused(r);",
        ));
    }

    #[test]
    fn refusals_are_not_targets() {
        // A final state whose rows are all refused is fine.
        passes(&machine(
            "A, B",
            "X, Y",
            "A",
            "B",
            "",
            "A + X => B; A + Y => refused(r); B + X => refused(s); B + Y => refused(s);",
        ));
        // A cycle made only of refusals is not a cycle under acyclic.
        passes(&machine(
            "A, B",
            "X, Y",
            "A",
            "B",
            "acyclic;",
            "A + X => refused(r); A + Y => B; B + X => refused(r); B + Y => refused(r);",
        ));
    }

    #[test]
    fn missing_row_and_unknown_state_combine() {
        let t = machine("A, B", "X, Y", "A", "", "", "A + X => Nope; B + X => A;");
        let all = messages(&t);
        assert!(
            all.iter().any(|m| m.starts_with("unknown state")),
            "got {all:?}"
        );
        assert!(
            all.iter().any(|m| m.starts_with("missing row")),
            "got {all:?}"
        );
    }
}
