use crate::private::Store;
use crate::{Door, HoldsMachine, Nothing, Outside, Wired};
use alloc::vec::Vec;
use core::marker::PhantomData;

/// Who sends or reads: a machine type, with its own id, or `Outside` and `Nothing`, with none.
pub trait Who: 'static {
    type MyId: Clone + 'static;
}
impl<T: HoldsMachine> Who for T {
    type MyId = T::Id;
}
impl Who for Outside {
    type MyId = ();
}
impl Who for Nothing {
    type MyId = ();
}

/// The door's outbox, the only one with `edit` and `restore`.
#[diagnostic::on_unimplemented(
    message = "`edit` and `restore` exist only at the door: emit an output, and let the door do it when the host answers"
)]
pub trait AtTheDoor {}
impl AtTheDoor for Outside {}

/// A word for "which machines", such as `Every<Call>`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not say which machine: use `Every<..>`, or `send_to` with the id you hold"
)]
pub trait Which<A: Door, Me: Who>: 'static {
    type T: Wired<A>;
    /// The ids it means, in id order, at the moment the message is reached in the queue.
    fn ids(app: &A, me: &Me::MyId) -> Vec<<Self::T as HoldsMachine>::Id>;
}

/// A `Which` whose machines cannot be missing, so `send` asks nothing about it.
#[diagnostic::on_unimplemented(message = "`{Self}` cannot be used with `send`")]
pub trait NeverMissing<A: Door, Me: Who>: Which<A, Me> {}

/// Every machine of type `T`.
pub struct Every<T>(PhantomData<fn() -> T>);
impl<A: Door + Store<T>, T: Wired<A>, Me: Who> Which<A, Me> for Every<T> {
    type T = T;
    fn ids(app: &A, _: &Me::MyId) -> Vec<T::Id> {
        app.store().iter().map(|(id, _)| id.clone()).collect()
    }
}
impl<A: Door + Store<T>, T: Wired<A>, Me: Who> NeverMissing<A, Me> for Every<T> {}
