use crate::private::{CanWire, IdKind};
use crate::Locked;

pub use state_graph_wiring_macros::HoldsMachine;

/// A struct that holds one machine, and the id it is known by.
///
/// Only `#[derive(HoldsMachine)]` with `#[machine(id = SomeId)]` implements this trait. A
/// handwritten impl is not supported: the program relies on the read and write accessors
/// reaching the same `Locked`, and Rust cannot stop a handwritten impl from returning two
/// different ones. The methods the derive writes carry `__derive_only` in their names.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a struct that holds a machine: name the struct, not its machine and not a word such as `Every<..>`, and write `#[derive(HoldsMachine)]` and `#[machine(id = ..)]` on it, with a field `machine: Locked<..>` (when they are there, the derive has an error of its own: fix that one first)"
)]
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

/// A machine whose parent is a machine of type `T`. Say it with `impl HasParent<T> for Child`
/// and put `Parent<T>` in the child's `Needs`.
///
/// The program reads the link once, when the machine is added, and keeps it. Changing the
/// answer of `parent_id` later, or editing the struct, moves nothing.
#[diagnostic::on_unimplemented(
    message = "`{Self}` needs `Parent<{T}>` but does not say which one: write `impl HasParent<{T}> for {Self}`",
    label = "`parent_id` answers with the id of the parent, or `None` when this one has none"
)]
pub trait HasParent<T: HoldsMachine>: HoldsMachine {
    /// The id of the parent, or `None` when this machine has no parent. Nothing is needed then.
    fn parent_id(&self) -> Option<T::Id>;
}
