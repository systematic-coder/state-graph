use crate::private::Starter;
use crate::{Door, HoldsMachine, Outbox};
use state_graph::Machine;

pub use state_graph_wiring_macros::Wiring;

/// The app struct: its fields are what the program holds.
///
/// Only `#[derive(Wiring)]` implements this trait. A handwritten impl is not supported: the
/// program trusts the plan the derive writes to list every `Machines<T>` field.
pub trait Wiring: Sized + 'static {
    /// What the struct holds. Written by the derive only; not part of the API.
    #[doc(hidden)]
    fn __derive_only_plan() -> crate::__private::Plan;
}

/// "Started by an event from outside"; also the sender type of the door's outbox.
pub struct Outside;

/// "Needs nothing", and the sender type of an ending machine's outbox, which can send and
/// cannot start machines.
pub struct Nothing;

/// One wired struct inside the app `A`: who may start it, and what it does on its effects and
/// on ending.
pub trait Wired<A: Door>: HoldsMachine {
    /// Who creates it, as history: `Outside`, or the machine type whose effect starts it.
    type StartedBy: Starter<A>;

    /// What to do with one effect of the machine. The machine has already moved; `id` is its id.
    fn on_effect(
        &self,
        id: &Self::Id,
        out: &mut Outbox<A, Self>,
        effect: <Self::Machine as Machine>::Effect,
    );

    /// What to do when the machine ends. The program does not call this, because nothing
    /// ends a machine. The id is a parameter because the outbox of an ending
    /// machine names no machine, so it cannot know the type of the id.
    fn on_end(&self, _id: &Self::Id, _out: &mut Outbox<A, Nothing>) {}
}
