use crate::{Outbox, Outside, Wiring};

/// The one way events enter the app, and what leaves it.
#[diagnostic::on_unimplemented(
    message = "the app `{Self}` has no door for events: write `impl Door for {Self}` with `type Event`, `type Out` and `fn door`"
)]
pub trait Door: Wiring {
    /// What the outside world tells the app.
    type Event;
    /// What the app hands back to the outside world.
    type Out;
    /// Turns one event into starts, restores, messages, edits and outputs, through the outbox. It
    /// sees the event and not the machines.
    fn door(out: &mut Outbox<Self, Outside>, event: Self::Event);
}
