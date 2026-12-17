use crate::limits::short_name;
use crate::needs_table::{Facts, InNeeds, NotInNeeds, UniqueFact};
use crate::private::{IdKind, Store};
use crate::read::SameIdType;
use crate::{Door, HoldsMachine, Nothing, Outside, Wired};
use alloc::vec;
use alloc::vec::Vec;
use core::marker::PhantomData;

/// Who sends or reads: a machine type, with its own id, or `Outside` with none, or `Nothing`,
/// an ending machine, whose id is whatever machine type and id is ending.
pub trait Who: 'static {
    type MyId: IdKind;
    /// Whether a message from this sender counts against the repeat limit. An event from
    /// outside is not a sender: the door runs once for each event.
    const COUNTS: bool = true;
    /// The name of the sender's type, for the sentence of a stop.
    fn name(_id: &Self::MyId) -> &'static str {
        short_name::<Self>()
    }
}
impl<T: HoldsMachine> Who for T {
    type MyId = T::Id;
}
impl Who for Outside {
    type MyId = ();
    const COUNTS: bool = false;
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
    message = "`{Self}` does not say which machine: use `Every<..>`, `SameId<..>` or `Unique<..>`, or `send_to` with the id you hold"
)]
pub trait Which<A: Door, Me: Who>: 'static {
    type T: Wired<A>;
    /// Whether the word means one machine, so that finding none is a missing target with no id
    /// to name.
    const ONE: bool = false;
    /// The ids it means, in id order, at the moment the message is reached in the queue.
    fn ids(app: &A, me: &Me::MyId) -> Vec<<Self::T as HoldsMachine>::Id>;
}

/// A `Which` whose machines cannot be missing, so `send` asks nothing about it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used with `send`: if its machine may be missing, use `send_maybe` and say what happens when it is gone"
)]
pub trait NeverMissing<A: Door, Me: Who>: Which<A, Me> {}

/// A `Which` whose machine may be missing, so `send_maybe` asks what to do then.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used with `send_maybe`: if its machines are never missing, use `send`"
)]
pub trait CanBeGone<A: Door, Me: Who>: Which<A, Me> {}

/// Every machine of type `T`.
pub struct Every<T>(PhantomData<fn() -> T>);
/// The machine of type `T` with my id. Both machines must use the same id type.
pub struct SameId<T>(PhantomData<fn() -> T>);
/// The one machine of type `T`. A second one is refused.
pub struct Unique<T>(PhantomData<fn() -> T>);

impl<A: Door + Store<T>, T: Wired<A>, Me: Who> Which<A, Me> for Every<T> {
    type T = T;
    fn ids(app: &A, _: &Me::MyId) -> Vec<T::Id> {
        app.store().iter().map(|(id, _)| id.clone()).collect()
    }
}
impl<A: Door + Store<T>, T: Wired<A>, Me: Who> NeverMissing<A, Me> for Every<T> {}

impl<A: Door + Store<T>, T: Wired<A>, Me: Facts<A, T>> Which<A, Me> for SameId<T>
where
    T::Id: SameIdType<<Me::Me as HoldsMachine>::Id>,
{
    type T = T;
    const ONE: bool = true;
    fn ids(_: &A, me: &Me::MyId) -> Vec<T::Id> {
        vec![<T::Id as SameIdType<_>>::from_mine(Me::id(me)).clone()]
    }
}
impl<A: Door + Store<T>, T: Wired<A>, Me: Facts<A, T>> NeverMissing<A, Me> for SameId<T>
where
    T::Id: SameIdType<<Me::Me as HoldsMachine>::Id>,
    Me::SameIdNeeded: InNeeds<SameId<T>, Me>,
{
}
impl<A: Door + Store<T>, T: Wired<A>, Me: Facts<A, T>> CanBeGone<A, Me> for SameId<T>
where
    T::Id: SameIdType<<Me::Me as HoldsMachine>::Id>,
    Me::SameIdNeeded: NotInNeeds<SameId<T>, Me>,
{
}

impl<A: Door + Store<T>, T: Wired<A>, Me: Who> Which<A, Me> for Unique<T> {
    type T = T;
    const ONE: bool = true;
    fn ids(app: &A, _: &Me::MyId) -> Vec<T::Id> {
        app.store()
            .iter()
            .take(1)
            .map(|(id, _)| id.clone())
            .collect()
    }
}
impl<A: Door + Store<T>, T: Wired<A>, Me: UniqueFact<A, T>> NeverMissing<A, Me> for Unique<T> where
    Me::Needed: InNeeds<Unique<T>, Me>
{
}
impl<A: Door + Store<T>, T: Wired<A>, Me: UniqueFact<A, T>> CanBeGone<A, Me> for Unique<T> where
    Me::Needed: NotInNeeds<Unique<T>, Me>
{
}
