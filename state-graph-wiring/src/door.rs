use crate::{Outbox, Outside, Wiring};

/// The one way events enter the app, and what leaves it.
pub trait Door: Wiring {
    /// What the outside world tells the app.
    type Event;
    /// What the app hands back to the outside world.
    type Out;
    /// Turns one event into starts and restores, through the outbox.
    fn door(out: &mut Outbox<Self, Outside>, event: Self::Event);
}
