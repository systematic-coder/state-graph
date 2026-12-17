use crate::private::{CanWire, IdKind};
use crate::Locked;

pub use state_graph_wiring_macros::HoldsMachine;

/// A struct that holds one machine, and the id it is known by.
///
/// Written by `#[derive(HoldsMachine)]` with `#[machine(id = SomeId)]`; the trait is public so
/// that it can also be written by hand.
pub trait HoldsMachine: Sized + 'static {
    /// The machine this struct holds.
    type Machine: CanWire;
    /// The id the machine is known by. Two machines that name the same type share one id space.
    type Id: IdKind;
    /// The machine, for reading.
    fn machine(&self) -> &Locked<Self::Machine>;
    /// The machine slot. A `Locked` cannot be stepped from outside, so this hands out no way to
    /// move the machine.
    fn machine_mut(&mut self) -> &mut Locked<Self::Machine>;
}
