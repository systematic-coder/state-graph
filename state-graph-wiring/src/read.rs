//! Readers: what a machine reads to know whether it still lives. Hidden plumbing; a person
//! writes the words (`SameId<Call>`, `Unique<Turn>`, `Nothing`, tuples of them) in `Needs`.
use crate::private::Store;
use crate::which::Who;
use crate::{Every, HoldsMachine, Nothing, SameId, Unique};

/// What kind of reader a dependency is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    SameId,
    Unique,
    Every,
}

/// One thing a reader reads: the full name of a machine type, and how.
#[derive(Clone, Copy)]
pub struct Dep {
    pub name: &'static str,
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
pub struct Ctx<'a, A> {
    pub(crate) app: &'a A,
}

/// Something a machine reads. `Me` is who owns the read.
pub trait Read<A, Me: Who> {
    /// What it reads, as numbers for the build.
    const DEPS: Deps = [None; 4];
    type Item<'a>
    where
        A: 'a;
    /// The item, or `None` when something it reads is missing.
    fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::MyId, me: &Me) -> Option<Self::Item<'a>>;
}

/// Which readers may stand in `Needs`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot stand in `Needs`: a need that may be missing is `Parent<..>`, or a check in `lives_while`"
)]
pub trait Needable {}
impl Needable for Nothing {}
impl<T> Needable for SameId<T> {}
impl<T> Needable for Unique<T> {}
impl<T> Needable for Every<T> {}

impl<A, Me: Who> Read<A, Me> for Nothing {
    type Item<'a>
        = ()
    where
        A: 'a;
    fn fetch<'a>(_: &Ctx<'a, A>, _: &Me::MyId, _: &Me) -> Option<()> {
        Some(())
    }
}

/// Both machines use one id type: the id of one is the id of the other.
#[diagnostic::on_unimplemented(
    message = "SameId needs one id type on both machines: here one uses `{Me}` and the other `{Self}`"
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

impl<A: Store<T>, T: HoldsMachine, Me: HoldsMachine> Read<A, Me> for SameId<T>
where
    T::Id: SameIdType<Me::Id>,
{
    const DEPS: Deps = [
        Some(Dep {
            name: T::__DERIVE_ONLY_NAME,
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
        ctx.app.store().get(SameIdType::from_mine(id))
    }
}

impl<A: Store<T>, T: HoldsMachine, Me: Who> Read<A, Me> for Unique<T> {
    const DEPS: Deps = [
        Some(Dep {
            name: T::__DERIVE_ONLY_NAME,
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
        ctx.app.store().iter().next().map(|(_, value)| value)
    }
}

impl<A: Store<T>, T: HoldsMachine, Me: Who> Read<A, Me> for Every<T> {
    const DEPS: Deps = [
        Some(Dep {
            name: T::__DERIVE_ONLY_NAME,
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
        Some(ctx.app.store())
    }
}

macro_rules! tuples {
    ($($x:ident)+) => {
        impl<A, Me: Who, $($x: Read<A, Me>),+> Read<A, Me> for ($($x,)+) {
            const DEPS: Deps = merge(&[$($x::DEPS),+]);
            type Item<'a> = ($($x::Item<'a>,)+) where A: 'a;
            fn fetch<'a>(ctx: &Ctx<'a, A>, id: &Me::MyId, me: &Me) -> Option<Self::Item<'a>> {
                Some(($($x::fetch(ctx, id, me)?,)+))
            }
        }
        impl<$($x: Needable),+> Needable for ($($x,)+) {}
    };
}
tuples!(X Y);
tuples!(X Y Z);
tuples!(X Y Z W);
