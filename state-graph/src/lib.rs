#![no_std]
#![doc = include_str!("../../README.md")]

mod graph;
mod machine;
mod step;

pub use graph::{Graph, Row, StateInfo};
pub use machine::Machine;
pub use state_graph_macros::machine;
pub use step::Step;

/// Supporting traits the macro implements. Not part of the API.
#[doc(hidden)]
pub mod __private {
    /// Only `machine!` implements this, so a machine is always one the macro checked.
    pub trait Sealed {}
}
