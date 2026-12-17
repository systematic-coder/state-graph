use crate::limits::short_name;
use crate::needs_table::{Facts, InNeeds, NotInNeeds, OneIsKept, ParentIsNeeded, UniqueParentFact};
use crate::private::{IdKind, Store};
use crate::read::SameIdType;
use crate::{Door, HasParent, HoldsMachine, Nothing, Outside, Wired};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::cmp::Ordering;
use core::fmt;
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
    /// The sender as a machine of some type with an id, or `None` when it is no machine.
    fn machine(id: &Self::MyId) -> Option<Ender>;
}
impl<T: HoldsMachine> Who for T {
    type MyId = T::Id;
    fn machine(id: &T::Id) -> Option<Ender> {
        Some(Ender::of::<T>(id.clone()))
    }
}
impl Who for Outside {
    type MyId = ();
    const COUNTS: bool = false;
    fn machine(_: &()) -> Option<Ender> {
        None
    }
}
impl Who for Nothing {
    type MyId = Ender;
    fn name(id: &Ender) -> &'static str {
        id.name
    }
    fn machine(id: &Ender) -> Option<Ender> {
        Some(id.clone())
    }
}

/// The machine that is ending, as the sender of the messages its `on_end` pushes: its type and
/// its id, with the id's type erased.
#[derive(Clone)]
pub struct Ender {
    ty: TypeId,
    name: &'static str,
    id: Arc<dyn Any + Send + Sync>,
    order: fn(&dyn Any, &dyn Any) -> Ordering,
    show: fn(&dyn Any, &mut fmt::Formatter<'_>) -> fmt::Result,
}

fn order<I: IdKind>(a: &dyn Any, b: &dyn Any) -> Ordering {
    match (a.downcast_ref::<I>(), b.downcast_ref::<I>()) {
        (Some(a), Some(b)) => a.cmp(b),
        _ => Ordering::Equal,
    }
}

fn show<I: IdKind>(id: &dyn Any, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match id.downcast_ref::<I>() {
        Some(id) => fmt::Debug::fmt(id, f),
        None => Ok(()),
    }
}

impl Ender {
    pub(crate) fn of<T: HoldsMachine>(id: T::Id) -> Self {
        Self {
            ty: TypeId::of::<T>(),
            name: short_name::<T>(),
            id: Arc::new(id),
            order: order::<T::Id>,
            show: show::<T::Id>,
        }
    }
}

impl Ender {
    /// The id, when this is a machine of type `T`.
    pub(crate) fn id_of<T: HoldsMachine>(&self) -> Option<&T::Id> {
        if self.ty == TypeId::of::<T>() {
            self.id.downcast_ref::<T::Id>()
        } else {
            None
        }
    }
}

impl PartialEq for Ender {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Ender {}
impl PartialOrd for Ender {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Ender {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ty
            .cmp(&other.ty)
            .then_with(|| (self.order)(&*self.id, &*other.id))
    }
}
impl fmt::Debug for Ender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.show)(&*self.id, f)
    }
}

/// The door's outbox, the only one with `edit` and `restore`.
#[diagnostic::on_unimplemented(
    message = "`edit` and `restore` exist only at the door: emit an output, and let the door do it when the host answers"
)]
pub trait AtTheDoor {}
impl AtTheDoor for Outside {}

/// A word for "which machines", such as `Every<Call>`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not say which machine: write a word around the struct that holds it, such as `Every<..>`; a machine can also use `SameId<..>`, `Unique<..>` and, with `send_maybe`, `Parent<..>`. Or call `send_to::<..>` with that struct and the id you hold"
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
    message = "`{Self}` cannot be used with `send`, which takes only a word that always finds its machine. A `Parent<..>` may be missing: use `send_maybe` and say what happens when it is gone"
)]
pub trait NeverMissing<A: Door, Me: Who>: Which<A, Me> {}

/// A `Which` whose machine may be missing, so `send_maybe` asks what to do then.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used with `send_maybe`, which takes only a word whose machine may be missing. `Every<..>` is never missing: use `send`, which takes no `Gone`"
)]
pub trait CanBeGone<A: Door, Me: Who>: Which<A, Me> {}

/// Every machine of type `T`.
pub struct Every<T>(PhantomData<fn() -> T>);
/// The machine of type `T` with my id. Both machines must use the same id type.
pub struct SameId<T>(PhantomData<fn() -> T>);
/// The one machine of type `T`. A second one is refused.
pub struct Unique<T>(PhantomData<fn() -> T>);

/// The parent of type `T` of the machine that sends. Only a machine that has `Parent<T>` in its
/// `Needs` has one.
pub struct Parent<T>(PhantomData<fn() -> T>);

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

impl<A: Door + Store<T>, T: Wired<A>, Me: Who> Which<A, Me> for Unique<T>
where
    <A as Store<T>>::OnlyOne: OneIsKept<T>,
{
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
impl<A: Door + Store<T>, T: Wired<A>, Me: UniqueParentFact<A, T>> NeverMissing<A, Me> for Unique<T>
where
    Me::Needed: InNeeds<Unique<T>, Me>,
    <A as Store<T>>::OnlyOne: OneIsKept<T>,
{
}
impl<A: Door + Store<T>, T: Wired<A>, Me: UniqueParentFact<A, T>> CanBeGone<A, Me> for Unique<T>
where
    Me::Needed: NotInNeeds<Unique<T>, Me>,
    <A as Store<T>>::OnlyOne: OneIsKept<T>,
{
}

impl<A: Door + Store<P>, P: Wired<A>, Me: Facts<A, P> + UniqueParentFact<A, P>> Which<A, Me>
    for Parent<P>
where
    A: Store<Me::Me>,
    Me::Me: HasParent<P>,
{
    type T = P;
    const ONE: bool = true;
    fn ids(app: &A, me: &Me::MyId) -> Vec<P::Id> {
        <A as Store<Me::Me>>::store(app)
            .parent_link::<P>(Me::id(me))
            .cloned()
            .into_iter()
            .collect()
    }
}
impl<A: Door + Store<P>, P: Wired<A>, Me: Facts<A, P> + UniqueParentFact<A, P>> CanBeGone<A, Me>
    for Parent<P>
where
    A: Store<Me::Me>,
    Me::Me: HasParent<P>,
    <Me as UniqueParentFact<A, P>>::Needed: ParentIsNeeded<P, Me>,
{
}
