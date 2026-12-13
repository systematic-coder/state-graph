/// The table a `machine!` declaration compiles to, as plain data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Graph {
    pub name: &'static str,
    pub refusal_namespace: &'static str,
    /// Declaration order.
    pub states: &'static [StateInfo],
    /// Declaration order.
    pub inputs: &'static [&'static str],
    /// Declaration order.
    pub rows: &'static [Row],
    pub start: &'static str,
    pub finals: &'static [&'static str],
    pub acyclic: bool,
    pub reach_final: bool,
}

/// One state and its fields, each field written as `"name: Type"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateInfo {
    pub name: &'static str,
    pub fields: &'static [&'static str],
}

/// One row of the table: what a state does with an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub state: &'static str,
    pub input: &'static str,
    pub targets: &'static [&'static str],
    /// Refusal reasons, e.g. `"stale_answer"`.
    pub refusals: &'static [&'static str],
    /// Path text of the function that decides the row, e.g. `"matches_request"`.
    pub function: Option<&'static str>,
}
