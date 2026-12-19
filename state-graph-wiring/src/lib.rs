#![no_std]
#![doc = include_str!("../README.md")]

extern crate alloc;

mod attached;
mod compute;
mod deliver;
mod door;
mod gone;
mod holds;
mod limits;
mod locked;
mod machines;
mod needs_table;
mod outbox;
pub mod picture;
mod private;
mod program;
mod read;
mod refused;
mod report;
mod round;
mod sweep;
mod which;
mod wired;

pub use attached::Attached;
pub use compute::{Compute, ComputeEach, Computed, ComputedEach, MayBeMissing};
pub use door::Door;
pub use gone::{Code, Gone};
pub use holds::{HasParent, HoldsMachine};
pub use locked::Locked;
pub use machines::Machines;
pub use outbox::Outbox;
pub use private::HasMachines;
pub use program::Program;
pub use read::Facts;
pub use refused::{Refused, RefusedOf, StartRefusal};
pub use report::{RefusedEntry, Report};
pub use which::{Every, Parent, SameId, Unique};
pub use wired::{Nothing, Outside, Wired, Wiring};

/// Plumbing the derives write. Not part of the API, and no promise that it stays.
#[doc(hidden)]
pub mod __private {
    pub use crate::compute::{HasComputed, HasComputedEach, Maybe, ReadWord, ValueCtx, ValueRead};
    pub use crate::needs_table::{
        in_a_circle, levels, only_one, only_values, reads_itself, same_id_grid, start_faults,
        unique_and_parent_grid, Facts, InNeeds, Is, Node, NotInNeeds, OneIsKept, ParentIsNeeded,
        UniqueParentFact,
    };
    pub use crate::private::{CanWire, IdKind, MayStart, Starter, Store};
    pub use crate::program::Moment;
    pub use crate::read::{Ctx, Dep, Deps, Kind, Needable, Read, SameIdType};
    pub use crate::sweep::Plan;
    pub use crate::which::{AtTheDoor, CanBeGone, Ender, NeverMissing, Which, Who};
}
