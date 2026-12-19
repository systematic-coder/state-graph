//! Readers: what a machine reads to know whether it still lives. Hidden plumbing; a person
//! writes the words (`SameId<Call>`, `Unique<Turn>`, `Nothing`, tuples of them) in `Needs`.
use crate::private::Store;
use crate::which::{Ender, Who};
use crate::{Door, Every, HasParent, HoldsMachine, Nothing, Parent, SameId, Unique};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

/// What kind of reader a dependency is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    SameId,
    Unique,
    Every,
    Parent,
    /// Another computed value; `at` is its place among the app's values.
    Value,
}

/// One thing a reader reads: the position of a machine type in the app, and how.
#[derive(Clone, Copy)]
pub struct Dep {
    pub at: usize,
    pub kind: Kind,
}

/// What a reader reads: at most four things.
pub type Deps = [Option<Dep>; 4];

/// The first `Dep` of each in the list, in order. Tuples use it.
pub const fn merge(parts: &[Deps]) -> Deps {
    let mut out: Deps = [None; 4];
    let mut at = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut i = 0;
        while i < 4 {
            if let Some(dep) = parts[p][i] {
                assert!(
                    at < 4,
                    "a tuple of readers holds at most four things to read"
                );
                out[at] = Some(dep);
                at += 1;
            }
            i += 1;
        }
        p += 1;
    }
    out
}

/// What a reader can look at.
pub struct Ctx<'a, A: Door> {
    pub(crate) app: &'a A,
    /// What the host gave with this call.
    pub(crate) facts: &'a A::Facts,
    /// How far the reader has looked in the log of each machine type, by position in the app.
    pub(crate) seen: &'a [usize],
}

impl<A: Door> Ctx<'_, A> {
    /// The reader's place in the log of the type at `at`.
    pub(crate) fn from(&self, at: usize) -> usize {
        self.seen.get(at).copied().unwrap_or(0)
    }

    /// What was touched of `T` since the reader last looked.
    pub(crate) fn window<T: HoldsMachine>(&self) -> &[(T::Id, crate::machines::Touch)]
    where
        A: Store<T>,
    {
        <A as Store<T>>::store(self.app).window_from(self.from(<A as Store<T>>::AT))
    }
}

/// Which machines have to be asked again because something they read was touched.
pub struct Wake<I> {
    /// Every machine of the type has to be asked.
    pub(crate) all: bool,
    pub(crate) ids: BTreeSet<I>,
}

impl<I: Ord> Wake<I> {
    pub(crate) fn none() -> Self {
        Self {
            all: false,
            ids: BTreeSet::new(),
        }
    }
}

/// Something a machine reads. `Me` is who owns the read.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be read by `{Me}`",
    label = "`Needs` is `Nothing`, `SameId<..>`, `Unique<..>`, `Every<..>`, `Parent<..>`, or two to four of them in a tuple; one alone stands without a tuple"
)]
pub trait Read<A: Door, Me: Who> {
    /// What it reads, as numbers for the build.
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    /// The item, or `None` when something it reads is missing.
    fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::MyId, me: &Me) -> Option<Self::Item<'a>>;
    /// Adds the machines that have to be asked again because of what was touched since the
    /// reader last looked.
    fn wake(_ctx: &Ctx<'_, A>, _wake: &mut Wake<Me::MyId>) {}
    /// Adds the parents this machine names. The program asks once, when it adds the machine,
    /// and keeps and checks what it got.
    fn links(_me: &Me, _out: &mut Vec<Ender>) {}
    /// Whether one of these parents is not in the app. Asked when a machine is started.
    fn missing_parent(_app: &A, _parents: &[Ender]) -> bool {
        false
    }
    /// Adds what the `Needs` say, as written: the word and the full name of the type it names.
    /// The picture file reads this.
    fn words(out: &mut Vec<(&'static str, &'static str)>);
    /// Whether what the machine needs is the machine that started it: `Some(true)` when a need
    /// is the starter, `Some(false)` when a need is of the starter's type and is another
    /// machine, `None` when no need is of the starter's type. `Unique` is the one machine there
    /// is, so it is the starter whenever the types agree.
    fn is_its_starter(_id: &Me::MyId, _parents: &[Ender], _starter: &Ender) -> Option<bool> {
        None
    }
}

/// Whether anything of type `T` was touched since the reader last looked.
fn touched<A: Door + Store<T>, T: HoldsMachine>(ctx: &Ctx<'_, A>) -> bool {
    !ctx.window::<T>().is_empty()
}

/// Which readers may stand in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot stand in `Needs`",
    label = "`Needs` is `Nothing`, `SameId<..>`, `Unique<..>`, `Every<..>`, `Parent<..>`, or two to four of them in a tuple; one alone stands without a tuple"
)]
pub trait Needable {}
impl Needable for Nothing {}
impl Needable for Facts {}
impl<T> Needable for SameId<T> {}
impl<T> Needable for Unique<T> {}
impl<T> Needable for Every<T> {}
impl<T> Needable for Parent<T> {}

impl<A: Door, Me: Who> Read<A, Me> for Nothing {
    fn words(_: &mut Vec<(&'static str, &'static str)>) {}
    type Item<'a>
        = ()
    where
        A: 'a;
    fn fetch<'a>(_: &Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<()> {
        Some(())
    }
}

/// The facts the host gave with this call. A machine that writes `Facts` in `Needs` is asked
/// whether it lives again after every call, since the host may have given other facts. It never
/// keeps them: they are read at that call.
pub struct Facts;

impl<A: Door, Me: Who> Read<A, Me> for Facts {
    fn words(out: &mut Vec<(&'static str, &'static str)>) {
        out.push(("Facts", core::any::type_name::<A::Facts>()));
    }
    type Item<'a>
        = &'a A::Facts
    where
        A: 'a;
    fn fetch<'a>(ctx: &Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<&'a A::Facts> {
        Some(ctx.facts)
    }
    fn wake(_: &Ctx<'_, A>, wake: &mut Wake<Me::MyId>) {
        wake.all = true;
    }
}

/// Both machines use one id type: the id of one is the id of the other.
#[diagnostic::on_unimplemented(
    message = "`SameId` needs one id type on both machines, and here one has `{Me}` and the other `{Self}`: name the same type in both `#[machine(id = ..)]`, or, for a machine with another id, write `Parent<..>` in `Needs` and `Every<..>` in `Reads`"
)]
pub trait SameIdType<Me> {
    fn from_mine(me: &Me) -> &Self;
    fn to_mine(&self) -> Me;
}
impl<I: Clone> SameIdType<I> for I {
    fn from_mine(me: &I) -> &I {
        me
    }
    fn to_mine(&self) -> I {
        self.clone()
    }
}

impl<A: Door + Store<T>, T: HoldsMachine, Me: HoldsMachine> Read<A, Me> for SameId<T>
where
    T::Id: SameIdType<Me::Id>,
{
    fn words(out: &mut Vec<(&'static str, &'static str)>) {
        out.push(("SameId", core::any::type_name::<T>()));
    }
    const DEPS: Deps = [
        Some(Dep {
            at: <A as Store<T>>::AT,
            kind: Kind::SameId,
        }),
        None,
        None,
        None,
    ];
    type Item<'a>
        = &'a T
    where
        A: 'a;
    fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::Id, _: &Me) -> Option<&'a T> {
        <A as Store<T>>::store(ctx.app).get(SameIdType::from_mine(id))
    }
    fn wake(ctx: &Ctx<'_, A>, wake: &mut Wake<Me::Id>) {
        for (id, _) in ctx.window::<T>() {
            wake.ids.insert(id.to_mine());
        }
    }
    fn is_its_starter(id: &Me::Id, _: &[Ender], starter: &Ender) -> Option<bool> {
        let starter = starter.id_of::<T>()?;
        Some(starter.to_mine() == *id)
    }
}

impl<A: Door + Store<T>, T: HoldsMachine, Me: Who> Read<A, Me> for Unique<T> {
    fn words(out: &mut Vec<(&'static str, &'static str)>) {
        out.push(("Unique", core::any::type_name::<T>()));
    }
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
    fn fetch<'a>(ctx: &Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<&'a T> {
        <A as Store<T>>::store(ctx.app)
            .iter()
            .next()
            .map(|(_, value)| value)
    }
    fn wake(ctx: &Ctx<'_, A>, wake: &mut Wake<Me::MyId>) {
        wake.all |= touched::<A, T>(ctx);
    }
    fn is_its_starter(_: &Me::MyId, _: &[Ender], starter: &Ender) -> Option<bool> {
        starter.id_of::<T>().map(|_| true)
    }
}

impl<A: Door + Store<T>, T: HoldsMachine, Me: Who> Read<A, Me> for Every<T> {
    fn words(out: &mut Vec<(&'static str, &'static str)>) {
        out.push(("Every", core::any::type_name::<T>()));
    }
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
        = &'a crate::Machines<T>
    where
        A: 'a;
    fn fetch<'a>(ctx: &Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<&'a crate::Machines<T>> {
        Some(<A as Store<T>>::store(ctx.app))
    }
    fn wake(ctx: &Ctx<'_, A>, wake: &mut Wake<Me::MyId>) {
        wake.all |= touched::<A, T>(ctx);
    }
}

/// The parent is of another type, so it is read from the link the program keeps for this
/// machine. A machine with no parent has nothing to read and lives on; one whose parent is gone
/// ends.
impl<A: Door + Store<P> + Store<Me>, P: HoldsMachine, Me: HasParent<P>> Read<A, Me> for Parent<P> {
    fn words(out: &mut Vec<(&'static str, &'static str)>) {
        out.push(("Parent", core::any::type_name::<P>()));
    }
    const DEPS: Deps = [
        Some(Dep {
            at: <A as Store<P>>::AT,
            kind: Kind::Parent,
        }),
        None,
        None,
        None,
    ];
    type Item<'a>
        = Option<&'a P>
    where
        A: 'a;
    fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::Id, _: &Me) -> Option<Option<&'a P>> {
        let Some(parent) = <A as Store<Me>>::store(ctx.app).parent_link::<P>(id) else {
            return Some(None);
        };
        <A as Store<P>>::store(ctx.app).get(parent).map(Some)
    }
    fn wake(ctx: &Ctx<'_, A>, wake: &mut Wake<Me::Id>) {
        let children = <A as Store<Me>>::store(ctx.app);
        for (id, _) in ctx.window::<P>() {
            if let Some(ids) = children.children_of(&Ender::of::<P>(id.clone())) {
                wake.ids.extend(ids.iter().cloned());
            }
        }
    }
    fn links(me: &Me, out: &mut Vec<Ender>) {
        if let Some(parent) = me.parent_id() {
            out.push(Ender::of::<P>(parent));
        }
    }
    fn missing_parent(app: &A, parents: &[Ender]) -> bool {
        parents
            .iter()
            .find_map(|parent| parent.id_of::<P>())
            .is_some_and(|parent| <A as Store<P>>::store(app).get(parent).is_none())
    }
    fn is_its_starter(_: &Me::Id, parents: &[Ender], starter: &Ender) -> Option<bool> {
        let starter = starter.id_of::<P>()?;
        Some(
            parents
                .iter()
                .any(|parent| parent.id_of::<P>() == Some(starter)),
        )
    }
}

macro_rules! tuples {
    ($($x:ident)+) => {
        impl<A: Door, Me: Who, $($x: Read<A, Me>),+> Read<A, Me> for ($($x,)+) {
            const DEPS: Deps = merge(&[$($x::DEPS),+]);
            type Item<'a> = ($($x::Item<'a>,)+) where A: 'a;
            fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::MyId, me: &Me) -> Option<Self::Item<'a>> {
                Some(($($x::fetch(ctx, id, me)?,)+))
            }
            fn wake(ctx: &Ctx<'_, A>, wake: &mut Wake<Me::MyId>) {
                $($x::wake(ctx, wake);)+
            }
            fn words(out: &mut Vec<(&'static str, &'static str)>) {
                $($x::words(out);)+
            }
            fn links(me: &Me, out: &mut Vec<Ender>) {
                $($x::links(me, out);)+
            }
            fn missing_parent(app: &A, parents: &[Ender]) -> bool {
                false $(|| $x::missing_parent(app, parents))+
            }
            fn is_its_starter(id: &Me::MyId, parents: &[Ender], starter: &Ender) -> Option<bool> {
                [$($x::is_its_starter(id, parents, starter)),+]
                    .into_iter()
                    .fold(None, |all, one| match (all, one) {
                        (Some(a), Some(b)) => Some(a || b),
                        (a, None) => a,
                        (None, b) => b,
                    })
            }
        }
        impl<$($x: Needable),+> Needable for ($($x,)+) {}
    };
}
tuples!(X Y);
tuples!(X Y Z);
tuples!(X Y Z W);
