//! Computed values: facts about the whole app that are worked out from its machines, and from
//! other values, and kept by the program. A person writes a struct with `impl Compute<App>`,
//! a field `Computed<ThatStruct>` in the app struct, and asks `program.value::<ThatStruct>()`.
//! A value for each machine of one type (`ComputeEach`, `ComputedEach`, `value_of`) is worked
//! out the same way, after the whole-app values.
//!
//! A value is worked out again from scratch, never patched: once at the end of each call that
//! added, moved, edited or removed a machine, and once when the program is built. Nothing is
//! remembered about what a value read, so nothing can be forgotten. Values are worked out in
//! the order of what reads what, so a value never reads one that is out of date.
use crate::private::Store;
use crate::read::{merge, Dep, Deps, Kind, Needable, Read, SameIdType};
use crate::which::Who;
use crate::{Door, Every, HoldsMachine, Machines, Outside, Parent, SameId, Unique, Wired};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;
use core::marker::PhantomData;

/// A fact about the whole app, worked out from machines and other values.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a value of the whole app `{A}`: write `impl Compute<{A}> for {Self}`, or, when it has `impl ComputeEach<{A}>`, use `ComputedEach<{Self}>`, `value_of` and `values_of`"
)]
pub trait Compute<A: Door>: 'static {
    /// What it reads: `Every<T>`, `MayBeMissing<Unique<T>>`, `Computed<Other>`, or two to four
    /// of them in a tuple. It cannot read anything else, so it cannot read a clock.
    type Reads: ValueRead<A, Outside>;
    /// What it works out. Two outputs that are equal mean nothing changed.
    type Out: Clone + PartialEq + Debug + Send + Sync + 'static;
    /// Works the value out. It runs again whenever the app changed, so it must depend on
    /// nothing but `reads`.
    fn compute(reads: <Self::Reads as ValueRead<A, Outside>>::Item<'_>) -> Self::Out;
}

/// A fact about each machine of one type, worked out from that machine and from what else it
/// reads.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a value for each machine of `{A}`: write `impl ComputeEach<{A}> for {Self}`, or, when it has `impl Compute<{A}>`, use `Computed<{Self}>` and `value`"
)]
pub trait ComputeEach<A: Door>: 'static {
    /// The machine type that has one value each.
    type Of: Wired<A>;
    /// What it reads: `SameId<Of>` (that machine, always there), `MayBeMissing<SameId<Other>>`,
    /// `MayBeMissing<Unique<T>>`, `Every<T>`, `Computed<Other>`, or two to four of them in a
    /// tuple.
    type Reads: ValueRead<A, Self::Of>;
    /// What it works out. Two outputs that are equal mean nothing changed.
    type Out: Clone + PartialEq + Debug + Send + Sync + 'static;
    /// Works the value of the machine with this id out again whenever the app changed, so it
    /// must depend on nothing but its arguments.
    fn compute(
        id: &<Self::Of as HoldsMachine>::Id,
        reads: <Self::Reads as ValueRead<A, Self::Of>>::Item<'_>,
    ) -> Self::Out;
}

/// The field of the app struct that holds the place of the values of one `ComputeEach`.
pub struct ComputedEach<C>(PhantomData<fn() -> C>);

impl<C> Clone for ComputedEach<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for ComputedEach<C> {}
impl<C> Default for ComputedEach<C> {
    fn default() -> Self {
        Self(PhantomData)
    }
}
impl<C> Debug for ComputedEach<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ComputedEach")
    }
}
impl<C> PartialEq for ComputedEach<C> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The field of the app struct that holds the place of one value. It holds no data: the value
/// is kept by the program, so the app stays plain data.
pub struct Computed<C>(PhantomData<fn() -> C>);

impl<C> Clone for Computed<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for Computed<C> {}
impl<C> Default for Computed<C> {
    fn default() -> Self {
        Self(PhantomData)
    }
}
impl<C> Debug for Computed<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Computed")
    }
}
impl<C> PartialEq for Computed<C> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A reader that may find nothing, written around it in `Reads`: the item is an `Option`.
pub struct MayBeMissing<R>(PhantomData<fn() -> R>);

/// The app struct has a `Computed<C>` field.
#[diagnostic::on_unimplemented(
    message = "the app struct `{Self}` does not list `Computed<{C}>`: add a field `name: Computed<{C}>`"
)]
pub trait HasComputed<C>: Sized {
    /// Where the value stands among the app's values, in field order.
    const AT: usize;
}

/// The app struct has a `ComputedEach<C>` field.
#[diagnostic::on_unimplemented(
    message = "the app struct `{Self}` does not list `ComputedEach<{C}>`: add a field `name: ComputedEach<{C}>`"
)]
pub trait HasComputedEach<C>: Sized {
    /// Where the values stand among the app's values: after the whole-app ones, in field order.
    const AT: usize;
}

/// What a value can look at: the app and the values worked out so far.
pub struct ValueCtx<'a, A> {
    pub(crate) app: &'a A,
    pub(crate) values: &'a Values,
}

/// One thing a value reads, as words for the picture file.
pub struct ReadWord {
    pub(crate) maybe: bool,
    pub(crate) word: &'static str,
    pub(crate) full: &'static str,
}

/// Something a value reads.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot stand in `Reads`",
    label = "`Reads` is `Every<..>`, `MayBeMissing<Unique<..>>`, `Computed<..>`, or two to four of them in a tuple; a value of each machine can also read `SameId<..>` of its own type, and `MayBeMissing<SameId<..>>`"
)]
pub trait ValueRead<A, Me: Who> {
    /// What it reads, as numbers for the build.
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::MyId) -> Self::Item<'a>;
    fn words(out: &mut Vec<ReadWord>);
}

/// A reader that may find nothing, for `MayBeMissing`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot stand inside `MayBeMissing`",
    label = "only `Unique<..>` can, and in a value of each machine `SameId<..>` too; `Every<..>` and `Computed<..>` are always there, so write them bare"
)]
pub trait Maybe<A, Me: Who> {
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::MyId) -> Option<Self::Item<'a>>;
    fn word() -> (&'static str, &'static str);
}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for a bare `Unique` in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` may find no machine: write `MayBeMissing<{R}>` in `Reads` and handle `None` in `compute`"
)]
pub trait WrapIt<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `Parent` in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Reads`, nor inside `MayBeMissing`: a value has no parent. Read all machines of the type with `Every<..>`; in a `ComputeEach`, read the machine the value is for with `SameId<..>`"
)]
pub trait NoParentHere<R> {}

/// Never implemented. A value of the whole app has no id, so `SameId` inside `MayBeMissing` does not
/// build there; with this second impl for `SameId`, rustc shows the sentence of `Maybe` for it, and
/// not the one of `HoldsMachine` about `Outside`.
pub trait NoSameIdHere<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for a value of each machine in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Reads`: a value cannot read the value of each machine; read the machines it comes from with `Every<..>`, or a whole-app value with `Computed<..>`"
)]
pub trait NoEachInReads<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `MayBeMissing` in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Needs`: a machine ends when something it needs is missing. To live on without it, write `Every<..>` and look for the machine in `lives_while`"
)]
pub trait NotInNeedsMayBeMissing<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `Computed` in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Needs`: only machines can keep a machine alive. Write the machines the value is worked out from, such as `Every<..>`, and decide in `lives_while`"
)]
pub trait NotInNeedsComputed<R> {}

impl<A: Store<T>, T: HoldsMachine, Me: Who> ValueRead<A, Me> for Every<T> {
    const DEPS: Deps = [
        Some(Dep {
            at: <A as Store<T>>::AT,
            kind: Kind::Every,
        }),
        None,
        None,
        None,
    ];
    type Item<'a>
        = &'a Machines<T>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, _: &Me::MyId) -> &'a Machines<T> {
        <A as Store<T>>::store(ctx.app)
    }
    fn words(out: &mut Vec<ReadWord>) {
        out.push(ReadWord {
            maybe: false,
            word: "Every",
            full: core::any::type_name::<T>(),
        });
    }
}

impl<A: Store<T>, T: HoldsMachine, Me: Who> Maybe<A, Me> for Unique<T> {
    const DEPS: Deps = [
        Some(Dep {
            at: <A as Store<T>>::AT,
            kind: Kind::Unique,
        }),
        None,
        None,
        None,
    ];
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, _: &Me::MyId) -> Option<&'a T> {
        <A as Store<T>>::store(ctx.app)
            .iter()
            .next()
            .map(|(_, value)| value)
    }
    fn word() -> (&'static str, &'static str) {
        ("Unique", core::any::type_name::<T>())
    }
}

impl<A, Me: Who, R: Maybe<A, Me>> ValueRead<A, Me> for MayBeMissing<R> {
    const DEPS: Deps = R::DEPS;
    type Item<'a>
        = Option<R::Item<'a>>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::MyId) -> Option<R::Item<'a>> {
        R::fetch(ctx, id)
    }
    fn words(out: &mut Vec<ReadWord>) {
        let (word, full) = R::word();
        out.push(ReadWord {
            maybe: true,
            word,
            full,
        });
    }
}

impl<A: Door + HasComputed<C>, Me: Who, C: Compute<A>> ValueRead<A, Me> for Computed<C> {
    const DEPS: Deps = [
        Some(Dep {
            at: <A as HasComputed<C>>::AT,
            kind: Kind::Value,
        }),
        None,
        None,
        None,
    ];
    type Item<'a>
        = &'a C::Out
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, _: &Me::MyId) -> &'a C::Out {
        match ctx.values.get::<C::Out>(<A as HasComputed<C>>::AT) {
            Some(out) => out,
            None => unreachable!("a value is worked out before any value that reads it"),
        }
    }
    fn words(out: &mut Vec<ReadWord>) {
        out.push(ReadWord {
            maybe: false,
            word: "Computed",
            full: core::any::type_name::<C>(),
        });
    }
}

impl<A, Me: Who, T: 'static> ValueRead<A, Me> for Unique<T>
where
    (): WrapIt<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>, _: &Me::MyId) -> &'a T {
        unreachable!("a bare `Unique` in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}

impl<A, Me: Who, T: 'static> ValueRead<A, Me> for Parent<T>
where
    (): NoParentHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>, _: &Me::MyId) -> &'a T {
        unreachable!("`Parent` in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}
impl<A, Me: Who, T: 'static> Maybe<A, Me> for Parent<T>
where
    (): NoParentHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>, _: &Me::MyId) -> Option<&'a T> {
        None
    }
    fn word() -> (&'static str, &'static str) {
        ("Parent", "")
    }
}

/// The machine of a value of each machine, which is always there. Only its own type: another
/// type's machine may be missing, so it is read as `MayBeMissing<SameId<..>>`.
impl<A: Store<T>, T: HoldsMachine, Me: Who> ValueRead<A, Me> for SameId<T>
where
    (): OnlyItsOwn<Me, T>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::MyId) -> &'a T {
        match <A as Store<T>>::store(ctx.app).get(<() as OnlyItsOwn<Me, T>>::id(id)) {
            Some(machine) => machine,
            None => {
                unreachable!("a value of each machine is worked out for machines that are there")
            }
        }
    }
    fn words(out: &mut Vec<ReadWord>) {
        out.push(ReadWord {
            maybe: false,
            word: "SameId",
            full: core::any::type_name::<T>(),
        });
    }
}

/// Implemented only for a machine's own type, and asked of `()`, so that rustc shows this
/// sentence: a bare `SameId` in `Reads` of a whole-app value or of a value of another machine
/// type.
#[diagnostic::on_unimplemented(
    message = "`SameId<{T}>` cannot stand bare here: it reads the `{T}` with the same id, which only a value of each `{T}` always has. A whole-app value reads machines with `Every<..>`; a value of another machine type writes `MayBeMissing<SameId<{T}>>`"
)]
pub trait OnlyItsOwn<Me: Who, T: HoldsMachine> {
    fn id(id: &Me::MyId) -> &T::Id;
}
impl<T: HoldsMachine> OnlyItsOwn<T, T> for () {
    fn id(id: &T::Id) -> &T::Id {
        id
    }
}

impl<A: Store<T>, T: HoldsMachine, Me: HoldsMachine> Maybe<A, Me> for SameId<T>
where
    T::Id: SameIdType<Me::Id>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::Id) -> Option<&'a T> {
        <A as Store<T>>::store(ctx.app).get(SameIdType::from_mine(id))
    }
    fn word() -> (&'static str, &'static str) {
        ("SameId", core::any::type_name::<T>())
    }
}

impl<A, T: 'static> Maybe<A, Outside> for SameId<T>
where
    (): NoSameIdHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>, _: &()) -> Option<&'a T> {
        None
    }
    fn word() -> (&'static str, &'static str) {
        ("SameId", "")
    }
}

impl<A, Me: Who, C: 'static> ValueRead<A, Me> for ComputedEach<C>
where
    (): NoEachInReads<Self>,
{
    type Item<'a>
        = ()
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>, _: &Me::MyId) {
        unreachable!("a value of each machine in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}

impl<A: crate::Door, Me: Who, R> Read<A, Me> for MayBeMissing<R>
where
    (): NotInNeedsMayBeMissing<Self>,
{
    type Item<'a>
        = ()
    where
        A: 'a;
    fn fetch<'a>(_: &crate::read::Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<()> {
        None
    }
    fn words(_: &mut Vec<(&'static str, &'static str)>) {}
}
impl<R> Needable for MayBeMissing<R> where (): NotInNeedsMayBeMissing<Self> {}

impl<A: crate::Door, Me: Who, C> Read<A, Me> for Computed<C>
where
    (): NotInNeedsComputed<Self>,
{
    type Item<'a>
        = ()
    where
        A: 'a;
    fn fetch<'a>(_: &crate::read::Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<()> {
        None
    }
    fn words(_: &mut Vec<(&'static str, &'static str)>) {}
}
impl<C> Needable for Computed<C> where (): NotInNeedsComputed<Self> {}

macro_rules! tuples {
    ($($x:ident)+) => {
        impl<A, Me: Who, $($x: ValueRead<A, Me>),+> ValueRead<A, Me> for ($($x,)+) {
            const DEPS: Deps = merge(&[$($x::DEPS),+]);
            type Item<'a> = ($($x::Item<'a>,)+) where A: 'a;
            fn fetch<'a>(ctx: &ValueCtx<'a, A>, id: &Me::MyId) -> Self::Item<'a> {
                ($($x::fetch(ctx, id),)+)
            }
            fn words(out: &mut Vec<ReadWord>) {
                $($x::words(out);)+
            }
        }
    };
}
tuples!(X Y);
tuples!(X Y Z);
tuples!(X Y Z W);

/// One stored output, with its type erased so the program can hold every value in one list and
/// copy them all.
trait Slot: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;
    fn clone_box(&self) -> Box<dyn Slot>;
}

struct Cell<O>(O);

impl<O: Clone + Send + Sync + 'static> Slot for Cell<O> {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
    fn clone_box(&self) -> Box<dyn Slot> {
        Box::new(Cell(self.0.clone()))
    }
}

/// The outputs of the values, by position in the app's field order. Only the program writes
/// them.
pub(crate) struct Values {
    slots: Vec<Option<Box<dyn Slot>>>,
}

impl Values {
    pub(crate) fn with_len(len: usize) -> Self {
        Self {
            slots: (0..len).map(|_| None).collect(),
        }
    }

    pub(crate) fn get<O: 'static>(&self, at: usize) -> Option<&O> {
        let slot = self.slots.get(at)?.as_ref()?;
        slot.as_any().downcast_ref::<Cell<O>>().map(|cell| &cell.0)
    }

    /// Takes the output at `at` out, to change it in place; `keep` puts it back.
    pub(crate) fn take<O: 'static>(&mut self, at: usize) -> Option<O> {
        let slot = self.slots.get_mut(at)?.take()?;
        match slot.into_any().downcast::<Cell<O>>() {
            Ok(cell) => Some(cell.0),
            Err(_) => None,
        }
    }

    pub(crate) fn keep<O: Clone + Send + Sync + 'static>(&mut self, at: usize, new: O) {
        if let Some(slot) = self.slots.get_mut(at) {
            *slot = Some(Box::new(Cell(new)));
        }
    }

    /// Keeps `new` and says so when it is not what was there.
    pub(crate) fn put<O: Clone + PartialEq + Send + Sync + 'static>(
        &mut self,
        at: usize,
        new: O,
    ) -> bool {
        if self.get::<O>(at) == Some(&new) {
            return false;
        }
        if let Some(slot) = self.slots.get_mut(at) {
            *slot = Some(Box::new(Cell(new)));
        }
        true
    }
}

impl Clone for Values {
    fn clone(&self) -> Self {
        Self {
            slots: self
                .slots
                .iter()
                .map(|slot| slot.as_ref().map(|slot| slot.clone_box()))
                .collect(),
        }
    }
}

/// Works one value out again and keeps the output. Says whether it differs from the old one.
pub(crate) fn refresh<A: Door + HasComputed<C>, C: Compute<A>>(
    app: &A,
    values: &mut Values,
) -> bool {
    let out = {
        let ctx = ValueCtx {
            app,
            values: &*values,
        };
        C::compute(<C::Reads as ValueRead<A, Outside>>::fetch(&ctx, &()))
    };
    values.put(<A as HasComputed<C>>::AT, out)
}

/// Works the values of one `ComputeEach` out again for every machine that is there, keeps them,
/// and appends to `changed`, in id order, the ids that had no value and those whose output
/// differs from the old one. The values of `removed`, the machines that went away in this call,
/// are dropped first, so an id that was used again counts as one that had no value.
pub(crate) fn refresh_each<A, C>(
    app: &A,
    values: &mut Values,
    removed: &[<C::Of as HoldsMachine>::Id],
    changed: &mut Vec<<C::Of as HoldsMachine>::Id>,
) where
    A: Door + HasComputedEach<C> + Store<C::Of>,
    C: ComputeEach<A>,
{
    let at = <A as HasComputedEach<C>>::AT;
    let mut kept: BTreeMap<<C::Of as HoldsMachine>::Id, C::Out> =
        values.take(at).unwrap_or_default();
    for id in removed {
        kept.remove(id);
    }
    let ctx = ValueCtx {
        app,
        values: &*values,
    };
    for (id, _) in <A as Store<C::Of>>::store(app).iter() {
        let out = C::compute(id, <C::Reads as ValueRead<A, C::Of>>::fetch(&ctx, id));
        match kept.get_mut(id) {
            Some(old) if *old == out => {}
            Some(old) => {
                *old = out;
                changed.push(id.clone());
            }
            None => {
                kept.insert(id.clone(), out);
                changed.push(id.clone());
            }
        }
    }
    values.keep(at, kept);
}

/// The value of one machine, as kept.
pub(crate) fn value_of<'v, A, C>(
    values: &'v Values,
    id: &<C::Of as HoldsMachine>::Id,
) -> Option<&'v C::Out>
where
    A: Door + HasComputedEach<C>,
    C: ComputeEach<A>,
{
    values
        .get::<BTreeMap<<C::Of as HoldsMachine>::Id, C::Out>>(<A as HasComputedEach<C>>::AT)?
        .get(id)
}

/// The values of every machine, in id order.
pub(crate) fn values_of<A, C>(
    values: &Values,
) -> impl Iterator<Item = (&<C::Of as HoldsMachine>::Id, &C::Out)>
where
    A: Door + HasComputedEach<C>,
    C: ComputeEach<A>,
{
    values
        .get::<BTreeMap<<C::Of as HoldsMachine>::Id, C::Out>>(<A as HasComputedEach<C>>::AT)
        .into_iter()
        .flat_map(|map| map.iter())
}
