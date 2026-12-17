use crate::private::{CanWire, IdKind};
use crate::Locked;

pub use state_graph_wiring_macros::HoldsMachine;

/// A struct that holds one machine, and the id it is known by.
///
/// Only `#[derive(HoldsMachine)]` with `#[machine(id = SomeId)]` implements this trait. A
/// handwritten impl is not supported: the program relies on the read and write accessors
/// reaching the same `Locked`, and Rust cannot stop a handwritten impl from returning two
/// different ones. The methods the derive writes carry `__derive_only` in their names.
pub trait HoldsMachine: Sized + 'static {
    /// The machine this struct holds.
    type Machine: CanWire;
    /// The id the machine is known by. Two machines that name the same type share one id space.
    type Id: IdKind;

    /// Written by the derive only.
    #[doc(hidden)]
    fn __derive_only_locked(&self) -> &Locked<Self::Machine>;

    /// Written by the derive only. Only the program writes through it: a `Locked` cannot be
    /// stepped from outside.
    #[doc(hidden)]
    fn __derive_only_locked_mut(&mut self) -> &mut Locked<Self::Machine>;

    /// The full name of the type, `module::Type`. Written by the derive only; the app's table
    /// of needs looks types up by it.
    #[doc(hidden)]
    const __DERIVE_ONLY_NAME: &'static str;

    /// The machine, for reading.
    fn machine(&self) -> &Locked<Self::Machine> {
        self.__derive_only_locked()
    }
}
