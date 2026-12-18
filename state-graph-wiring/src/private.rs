use crate::{HoldsMachine, Machines, Outside};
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
        Refusal: coded_error::CodedError + Send + Sync,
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
            Refusal: coded_error::CodedError + Send + Sync,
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
    message = "the app struct `{Self}` has no `Machines<{T}>`: add a field `name: Machines<{T}>`"
)]
pub trait Store<T: HoldsMachine>: Sized {
    /// Whether some `Unique<T>` names this type, so that a second machine of it is refused.
    const ONLY_ONE: bool;
    /// `Is<1>` when `ONLY_ONE`, so that a bound can ask for it.
    type OnlyOne;
    /// Where `T` stands in the app's list of machine types: the number the needs table uses.
    const AT: usize;
    fn store(&self) -> &Machines<T>;
    fn store_mut(&mut self) -> &mut Machines<T>;
}

/// An app struct with a `Machines<T>` field, so that code of your own can be generic over the
/// machine type, as `Attached` is. Every app struct with such a field has it.
pub trait HasMachines<T: HoldsMachine> {
    /// All machines of type `T`.
    fn machines(&self) -> &Machines<T>;
}

impl<A: Store<T>, T: HoldsMachine> HasMachines<T> for A {
    fn machines(&self) -> &Machines<T> {
        self.store()
    }
}

/// Who may start a machine: `Outside`, or a machine type that has a `Machines<..>` field in the app.
pub trait Starter<A> {
    /// Where the starter stands in the app's list of machine types; `None` for `Outside`.
    const AT: Option<usize>;
    /// The full name of the starter's type, for the picture file.
    fn name() -> &'static str;
}
impl<A> Starter<A> for Outside {
    const AT: Option<usize> = None;
    fn name() -> &'static str {
        core::any::type_name::<Outside>()
    }
}
impl<A: Store<T>, T: HoldsMachine> Starter<A> for T {
    const AT: Option<usize> = Some(<A as Store<T>>::AT);
    fn name() -> &'static str {
        core::any::type_name::<T>()
    }
}

/// A machine whose `StartedBy` is `Me` may be started by the outbox of `Me` and by no other.
#[diagnostic::on_unimplemented(
    message = "this machine cannot be started here: its `StartedBy` is `{Self}`, and this is the outbox of `{Me}`",
    label = "start it in `on_effect` of its `StartedBy`, or at the door when that is `Outside`, or change its `StartedBy`; `on_end` starts nothing"
)]
pub trait MayStart<Me> {}
impl<T> MayStart<T> for T {}
