#![no_std]
#![doc = include_str!("../../README.md")]

extern crate alloc;

mod change;
mod fold;
mod graph;
mod machine;
mod running;
mod step;

pub use change::Change;
pub use fold::{fold_skip, fold_stop, settle, OverCap, Run, Settled, Skipped, Stepped, StoppedAt};
pub use graph::{Graph, Row, RowUnchanged, StateInfo};
pub use machine::{Machine, NoEffect, NoGiven, NoShared};
pub use running::{Applied, Running};
pub use state_graph_macros::machine;
pub use step::Step;

/// Supporting traits the macro implements. Not part of the API.
#[doc(hidden)]
pub mod __private {
    /// Only `machine!` implements this, so a machine is always one the macro checked.
    pub trait Sealed {}

    /// The `Vec` generated code names, so a `#![no_std]` consumer needs no `std` path.
    pub use alloc::vec::Vec;
}
