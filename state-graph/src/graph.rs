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
    /// The shared data type as written (`"Books"`), if the machine declares shared data.
    pub shared: Option<&'static str>,
    /// Final states that have no shared data (`except [..]`), in the order written.
    pub shared_except: &'static [&'static str],
    /// Effect names (the `Effect` variants), in reaction list order. Empty when the machine has no reactions.
    pub effects: &'static [&'static str],
    /// Reaction function names, in list order, so a message can name one.
    pub reactions: &'static [&'static str],
    /// The names of the given facts, in declaration order.
    pub given: &'static [&'static str],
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
    /// Refusal codes, e.g. `"stale_answer"`.
    pub refusals: &'static [&'static str],
    /// Path text of the function that decides the row, e.g. `"matches_request"`.
    pub function: Option<&'static str>,
    /// Whether the row can answer unchanged.
    pub unchanged: RowUnchanged,
    /// The reason of a row marked `no_effects("why")`.
    pub no_effects: Option<&'static str>,
}

/// Whether a row can leave state and shared data as they were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowUnchanged {
    /// The row moves or refuses; it never answers unchanged.
    Never,
    /// `=> unchanged("why")`: the row never changes anything, for this reason.
    Always(&'static str),
    /// `=> A | unchanged by f`: the row function decides at run time. No reason text.
    Decided,
}
