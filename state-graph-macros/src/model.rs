//! The parsed `machine!` table as plain data.

use proc_macro2::Span;
use syn::{Ident, LitStr, Path, Type};

#[derive(Debug, Clone)]
pub struct Table {
    pub name: Ident,
    pub namespace: LitStr,
    pub derives: Vec<Path>,
    pub states: Vec<Kind>,
    pub inputs: Vec<Kind>,
    pub shared: Option<Shared>,
    pub given: Vec<Field>,
    pub reactions: Vec<Reaction>,
    pub start: Ident,
    pub finals: Vec<Ident>,
    pub acyclic: bool,
    pub reach_final: bool,
    pub rows: Vec<RowDecl>,
}

/// One line of `reactions { f -> Effect; }`.
#[derive(Debug, Clone)]
pub struct Reaction {
    pub function: Path,
    pub effect: Path,
}

impl Reaction {
    /// The `Effect` variant: the effect type's own name.
    pub fn variant(&self) -> Option<&Ident> {
        self.effect.segments.last().map(|segment| &segment.ident)
    }
}

/// `shared: Books;` or `shared: Books except [Closed];`.
#[derive(Debug, Clone)]
pub struct Shared {
    pub ty: Type,
    /// Final states that have no shared data. Empty when no `except` is written.
    pub except: Vec<Ident>,
}

/// A state or input kind. Empty `fields` means a unit kind.
#[derive(Debug, Clone)]
pub struct Kind {
    pub name: Ident,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: Ident,
    pub ty: Type,
}

/// One `State + Input => ...` line.
#[derive(Debug, Clone)]
pub struct RowDecl {
    pub state: Ident,
    pub input: Ident,
    pub targets: Vec<Ident>,
    pub refusals: Vec<Ident>,
    pub function: Option<Path>,
    pub unchanged: Unchanged,
    /// `no_effects("why")`: the promise that this row's move causes nothing.
    pub no_effects: Option<String>,
    /// Written `same`: the target is the state itself (already in `targets`).
    pub same: bool,
    /// Written inside brackets on either side, even around one name.
    pub grouped: bool,
    /// Which written row this came from, so a group's pairs can be told from another row.
    pub written: usize,
    pub span: Span,
}

impl RowDecl {
    /// The function of a grouped row or a `same` row. It sees the input, the shared data and
    /// the given facts, never the state, since one function serves several states.
    pub fn group_function(&self) -> Option<&Path> {
        self.function.as_ref().filter(|_| self.same || self.grouped)
    }

    /// A group function that can only stay: `same | refused(r) by f`. It returns
    /// `Result<(), Refusal>`, and only changing shared data gives it a job.
    pub fn group_function_only_stays(&self) -> bool {
        self.group_function().is_some() && self.same && matches!(self.unchanged, Unchanged::Never)
    }
}

/// The build error for `unchanged("why")` next to any other alternative or a function.
pub const UNCHANGED_ALONE: &str = "`unchanged(\"why\")` is a whole row, with no other answer and no function. Next to other answers, write `unchanged` without a reason and let the function decide (`=> A | unchanged by f`); to move, name the state";

/// Whether a row says `unchanged`, and in which form.
#[derive(Debug, Clone)]
pub enum Unchanged {
    /// The row does not mention it.
    Never,
    /// `unchanged("why")`: the whole row, with its reason.
    Always(LitStr),
    /// Bare `unchanged` among other alternatives: the row function decides.
    Decided,
}
