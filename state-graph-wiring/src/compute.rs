//! Computed values: facts about the whole app that are worked out from its machines, and from
//! other values, and kept by the program. A person writes a struct with `impl Compute<App>`,
//! a field `Computed<ThatStruct>` in the app struct, and asks `program.value::<ThatStruct>()`.
//!
//! A value is worked out again from scratch, never patched: once at the end of each call that
//! added, moved, edited or removed a machine, and once when the program is built. Nothing is
//! remembered about what a value read, so nothing can be forgotten. Values are worked out in
//! the order of what reads what, so a value never reads one that is out of date.
use crate::private::Store;
use crate::read::{merge, Dep, Deps, Kind, Needable, Read};
use crate::which::Who;
use crate::{Door, Every, HoldsMachine, Machines, Parent, SameId, Unique};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;
use core::marker::PhantomData;

/// A fact about the whole app, worked out from machines and other values.
pub trait Compute<A: Door>: 'static {
    /// What it reads: `Every<T>`, `MayBeMissing<Unique<T>>`, `Computed<Other>`, or two to four
    /// of them in a tuple. It cannot read anything else, so it cannot read a clock.
    type Reads: ValueRead<A>;
    /// What it works out. Two outputs that are equal mean nothing changed.
    type Out: Clone + PartialEq + Debug + Send + Sync + 'static;
    /// Works the value out. It runs again whenever the app changed, so it must depend on
    /// nothing but `reads`.
    fn compute(reads: <Self::Reads as ValueRead<A>>::Item<'_>) -> Self::Out;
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
    label = "`Reads` is `Every<..>`, `MayBeMissing<Unique<..>>`, `Computed<..>`, or two to four of them in a tuple"
)]
pub trait ValueRead<A> {
    /// What it reads, as numbers for the build.
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> Self::Item<'a>;
    fn words(out: &mut Vec<ReadWord>);
}

/// A reader that may find nothing, for `MayBeMissing`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot stand inside `MayBeMissing`",
    label = "only `Unique<..>` can"
)]
pub trait Maybe<A> {
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> Option<Self::Item<'a>>;
    fn word() -> (&'static str, &'static str);
}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for a bare `Unique` in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` may be missing here: write `MayBeMissing<..>` around it and handle `None`"
)]
pub trait WrapIt<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `Parent` in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Reads`, nor inside `MayBeMissing`: a value belongs to the whole app and has no parent; read the machines with `Every<..>`"
)]
pub trait NoParentHere<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `SameId` in `Reads`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Reads`: a value belongs to the whole app and has no id of its own; read the machines with `Every<..>`"
)]
pub trait NoSameIdHere<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `MayBeMissing` in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Needs`: a need that may be missing is `Parent<..>`, or a check in `lives_while`"
)]
pub trait NotInNeedsMayBeMissing<R> {}

/// Never implemented, and asked of `()`, so that rustc shows this sentence and not the root's: the sentence for `Computed` in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{R}` cannot stand in `Needs`: a need on a value would end a machine through a derived fact; read the machines it comes from"
)]
pub trait NotInNeedsComputed<R> {}

impl<A: Store<T>, T: HoldsMachine> ValueRead<A> for Every<T> {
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
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> &'a Machines<T> {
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

impl<A: Store<T>, T: HoldsMachine> Maybe<A> for Unique<T> {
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
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> Option<&'a T> {
        <A as Store<T>>::store(ctx.app)
            .iter()
            .next()
            .map(|(_, value)| value)
    }
    fn word() -> (&'static str, &'static str) {
        ("Unique", core::any::type_name::<T>())
    }
}

impl<A, R: Maybe<A>> ValueRead<A> for MayBeMissing<R> {
    const DEPS: Deps = R::DEPS;
    type Item<'a>
        = Option<R::Item<'a>>
    where
        A: 'a;
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> Option<R::Item<'a>> {
        R::fetch(ctx)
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

impl<A: Door + HasComputed<C>, C: Compute<A>> ValueRead<A> for Computed<C> {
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
    fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> &'a C::Out {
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

impl<A, T: 'static> ValueRead<A> for Unique<T>
where
    (): WrapIt<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>) -> &'a T {
        unreachable!("a bare `Unique` in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}

impl<A, T: 'static> ValueRead<A> for Parent<T>
where
    (): NoParentHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>) -> &'a T {
        unreachable!("`Parent` in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}
impl<A, T: 'static> Maybe<A> for Parent<T>
where
    (): NoParentHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>) -> Option<&'a T> {
        None
    }
    fn word() -> (&'static str, &'static str) {
        ("Parent", "")
    }
}

impl<A, T: 'static> ValueRead<A> for SameId<T>
where
    (): NoSameIdHere<Self>,
{
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(_: &ValueCtx<'a, A>) -> &'a T {
        unreachable!("`SameId` in `Reads` does not build")
    }
    fn words(_: &mut Vec<ReadWord>) {}
}

impl<A, Me: Who, R> Read<A, Me> for MayBeMissing<R>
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

impl<A, Me: Who, C> Read<A, Me> for Computed<C>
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
        impl<A, $($x: ValueRead<A>),+> ValueRead<A> for ($($x,)+) {
            const DEPS: Deps = merge(&[$($x::DEPS),+]);
            type Item<'a> = ($($x::Item<'a>,)+) where A: 'a;
            fn fetch<'a>(ctx: &ValueCtx<'a, A>) -> Self::Item<'a> {
                ($($x::fetch(ctx),)+)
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
    fn clone_box(&self) -> Box<dyn Slot>;
}

struct Cell<O>(O);

impl<O: Clone + Send + Sync + 'static> Slot for Cell<O> {
    fn as_any(&self) -> &dyn Any {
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
        C::compute(<C::Reads as ValueRead<A>>::fetch(&ctx))
    };
    values.put(<A as HasComputed<C>>::AT, out)
}
