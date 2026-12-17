use crate::private::Starter;
use crate::read::{Needable, Read};
use crate::{Door, HoldsMachine, Outbox};
use state_graph::Machine;

pub use state_graph_wiring_macros::Wiring;

/// The app struct: its fields are what the program holds.
///
/// Only `#[derive(Wiring)]` implements this trait. A handwritten impl is not supported: the
/// program trusts the plan the derive writes to list every `Machines<T>` field.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an app struct: write `#[derive(Default, Wiring)]` on it (when it is there, the derive has an error of its own: fix that one first)"
)]
pub trait Wiring: Sized + 'static {
    /// What the struct holds. Written by the derive only; not part of the API.
    #[doc(hidden)]
    fn __derive_only_plan() -> crate::__private::Plan<Self>
    where
        Self: Door;
}

/// "Started by an event from outside"; also the sender type of the door's outbox.
pub struct Outside;

/// "Needs nothing", and the sender type of an ending machine's outbox, which can send and
/// cannot start machines.
pub struct Nothing;

/// One wired struct inside the app `A`: who may start it, and what it does on its effects and
/// on ending.
#[diagnostic::on_unimplemented(
    message = "nothing says how `{Self}` lives in the app: write `impl Wired<{A}> for {Self}` with `type StartedBy`, `type Needs`, `fn lives_while` and `fn on_effect`"
)]
pub trait Wired<A: Door>: HoldsMachine {
    /// Who creates it: `Outside`, or the machine type whose effect starts it.
    type StartedBy: Starter<A>;

    /// What it needs to go on living: `Nothing`, or `SameId<T>` (the `T` with my id),
    /// `Unique<T>` (the one `T`), `Every<T>`, `Parent<T>` (the `T` that `HasParent` names), or a
    /// tuple of two to four of them. When something it needs is missing, it ends.
    type Needs: Read<A, Self> + Needable;

    /// Why this machine may go on living after the machine that started it is gone. A machine
    /// started by another machine must have that machine in its `Needs` (`SameId`, `Unique` or
    /// `Parent`), so it ends with it; `Some("why")` says in words why this one does not.
    /// It is an error where the starter is in `Needs` anyway, and with `StartedBy = Outside`.
    const MAY_OUTLIVE: Option<&'static str> = None;

    /// Whether the machine goes on living, given what it needs. It is asked when the machine,
    /// its data or something it needs has changed, and when the machine is new. It is not asked
    /// when a need is missing: then the machine ends.
    fn lives_while(&self, needs: <Self::Needs as Read<A, Self>>::Item<'_>) -> bool;

    /// What to do with one effect of the machine. The machine has already moved; `id` is its id.
    fn on_effect(
        &self,
        id: &Self::Id,
        out: &mut Outbox<A, Self>,
        effect: <Self::Machine as Machine>::Effect,
    );

    /// What to do when the machine ends: it is already out of the app. Its messages are queued
    /// and run in the same round, and count against the limits with this machine as the sender.
    /// The id is a parameter because the outbox of an ending machine names no machine, so it
    /// cannot know the type of the id.
    fn on_end(&self, _id: &Self::Id, _out: &mut Outbox<A, Nothing>) {}
}
