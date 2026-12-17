#![no_std]
#![doc = include_str!("../README.md")]

extern crate alloc;

mod deliver;
mod door;
mod gone;
mod holds;
mod limits;
mod locked;
mod machines;
mod needs_table;
mod outbox;
mod private;
mod program;
mod read;
mod report;
mod round;
mod versions;
mod which;
mod wired;

pub use door::Door;
pub use gone::{Code, Gone};
pub use holds::HoldsMachine;
pub use locked::Locked;
pub use machines::Machines;
pub use outbox::Outbox;
pub use program::Program;
pub use report::Report;
pub use which::{Every, SameId, Unique};
pub use wired::{Nothing, Outside, Wired, Wiring};

/// Plumbing the derives write. Not part of the API, and no promise that it stays.
#[doc(hidden)]
pub mod __private {
    pub use crate::needs_table::{
        levels, only_one, pairs, Facts, InNeeds, Is, Node, NotInNeeds, Pair, UniqueFact,
    };
    pub use crate::private::{CanWire, IdKind, MayStart, Plan, Starter, Store};
    pub use crate::read::{Ctx, Dep, Deps, Kind, Needable, Read, SameIdType};
    pub use crate::versions::Stamp;
    pub use crate::which::{AtTheDoor, CanBeGone, NeverMissing, Which, Who};
}
