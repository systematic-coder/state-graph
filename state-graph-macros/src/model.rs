//! The parsed `machine!` table as plain data. Checking it is Task 3's job.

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
    pub start: Ident,
    pub finals: Vec<Ident>,
    pub acyclic: bool,
    pub reach_final: bool,
    pub rows: Vec<RowDecl>,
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
    pub span: Span,
}

/// The build error for `unchanged("why")` next to any other alternative or a function.
pub const UNCHANGED_ALONE: &str = "a row that says `unchanged(\"why\")` has no target and no function: it changes nothing. Name the state instead if the row should move";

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
