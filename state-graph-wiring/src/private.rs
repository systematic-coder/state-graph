use crate::{HoldsMachine, Machines, Outside};
use alloc::vec::Vec;
use core::any::TypeId;
use core::fmt::Debug;
use state_graph::{Machine, NoGiven, Running};

/// What an id must be: ordered for a fixed iteration order, and safe to move between threads.
pub trait IdKind: Ord + Clone + Debug + Send + Sync + 'static {}
impl<T: Ord + Clone + Debug + Send + Sync + 'static> IdKind for T {}

/// Compares two machines by state and shared data. It is one trait because a bound on
/// `SharedNow` written in a generic signature does not reach callers.
pub trait CanWire:
    Machine<
        State: Clone + PartialEq + 'static,
        Shared: 'static,
        Input: Clone + Debug + 'static,
        Given = NoGiven,
    > + 'static
{
    fn same(a: &Running<Self>, b: &Running<Self>) -> bool;
}

impl<M> CanWire for M
where
    M: Machine<
            State: Clone + PartialEq + 'static,
            Shared: 'static,
            Input: Clone + Debug + 'static,
            Given = NoGiven,
        > + 'static,
    for<'a> M::SharedNow<'a>: PartialEq,
{
    fn same(a: &Running<M>, b: &Running<M>) -> bool {
        a.state() == b.state() && a.shared() == b.shared()
    }
}

/// The app struct has a `Machines<T>` field.
#[diagnostic::on_unimplemented(
    message = "the app struct `{Self}` has no `Machines<{T}>`: add a field for it"
)]
pub trait Store<T: HoldsMachine>: Sized {
    /// Whether some `Unique<T>` names this type, so that a second machine of it is refused.
    const ONLY_ONE: bool;
    fn store(&self) -> &Machines<T>;
    fn store_mut(&mut self) -> &mut Machines<T>;
}

/// Who may start a machine: `Outside`, or a machine type that has a `Machines<..>` field in the app.
pub trait Starter<A> {}
impl<A> Starter<A> for Outside {}
impl<A: Store<T>, T: HoldsMachine> Starter<A> for T {}

/// A machine whose `StartedBy` is `Me` may be started by the outbox of `Me` and by no other.
#[diagnostic::on_unimplemented(
    message = "this cannot be started here: its StartedBy is `{Self}`, and this is the outbox of `{Me}`"
)]
pub trait MayStart<Me> {}
impl<T> MayStart<T> for T {}

/// What the app struct holds, as the derive reads it.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub machines: Vec<MachineInfo>,
}

/// One `Machines<T>` field of the app.
#[derive(Clone, Debug)]
pub struct MachineInfo {
    pub name: &'static str,
    pub id: TypeId,
}

impl Plan {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn machine<T: HoldsMachine>(mut self) -> Self {
        self.machines.push(MachineInfo {
            name: core::any::type_name::<T>(),
            id: TypeId::of::<T>(),
        });
        self
    }
}
