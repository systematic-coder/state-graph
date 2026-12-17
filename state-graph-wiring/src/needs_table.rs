//! What the `Needs` of every machine type in the app say, worked out once at build time as
//! numbers. Types are positions in the app's list, so nothing here compares text.
use crate::read::{Dep, Deps, Kind};
use crate::which::Who;

/// One machine type of the app: its full name, and what its `Needs` read.
pub struct Node {
    pub name: &'static str,
    pub needs: Deps,
}

/// 1 when one of these reads says `kind` of the type at position `at`.
const fn reads(deps: &Deps, at: usize, kind: Kind) -> u8 {
    let mut i = 0;
    while i < 4 {
        if let Some(dep) = deps[i] {
            if dep.at == at && dep.kind as u8 == kind as u8 {
                return 1;
            }
        }
        i += 1;
    }
    0
}

/// 1 when `SameId` of the type at `at` is among these reads.
pub const fn same_id_in(deps: &Deps, at: usize) -> u8 {
    reads(deps, at, Kind::SameId)
}

/// 1 when `Unique` of the type at `at` is among these reads.
pub const fn unique_in(deps: &Deps, at: usize) -> u8 {
    reads(deps, at, Kind::Unique)
}

/// Which types are named by a `Unique` anywhere in the needs: a second machine of such a type
/// is refused.
pub const fn only_one<const N: usize>(nodes: &[Node; N]) -> [bool; N] {
    let mut ones = [false; N];
    let mut me = 0;
    while me < N {
        let mut i = 0;
        while i < 4 {
            if let Some(Dep {
                at,
                kind: Kind::Unique,
            }) = nodes[me].needs[i]
            {
                let t = at;
                if t < N {
                    ones[t] = true;
                }
            }
            i += 1;
        }
        me += 1;
    }
    ones
}

/// A type's level is one more than the highest level among the types its needs read, and 0
/// when it reads none.
pub const fn levels<const N: usize>(nodes: &[Node; N]) -> [u8; N] {
    let mut level = [0u8; N];
    let mut again = true;
    let mut fuel = N + 2;
    while again {
        assert!(fuel > 0, "the needs of these machines go in a circle");
        fuel -= 1;
        again = false;
        let mut me = 0;
        while me < N {
            let mut i = 0;
            while i < 4 {
                if let Some(Dep { at, .. }) = nodes[me].needs[i] {
                    let t = at;
                    if t < N && level[me] < level[t] + 1 {
                        level[me] = level[t] + 1;
                        again = true;
                    }
                }
                i += 1;
            }
            me += 1;
        }
    }
    level
}

/// A number written into a type, so a bound can ask for "needed" or "not needed".
pub struct Is<const N: u8>;

/// What the needs say about a pair of machine types. Written by `#[derive(Wiring)]` for every
/// pair. It is not written for `Outside` and `Nothing`: they are not living machines, and the
/// words that start from a living machine ask for this trait.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a living machine of `{A}`, and `SameId` starts from one: at the door and in `on_end` use `Every`, `Unique`, or `send_to` with the id you hold"
)]
pub trait Facts<A, T>: Who {
    /// This machine's own type, so its id can be asked for through the bound.
    type Me: crate::HoldsMachine;
    fn id(id: &Self::MyId) -> &<Self::Me as crate::HoldsMachine>::Id;
    /// `Is<1>` when `SameId<T>` is in this machine's needs.
    type SameIdNeeded;
}

/// Whether `Unique<T>` is in the needs. The door and an ending machine have it too: for them it
/// is never needed.
pub trait UniqueFact<A, T>: Who {
    type Needed;
}

#[diagnostic::on_unimplemented(
    message = "`{S}` is not in the `Needs` of `{Me}`, so it may be missing: use `send_maybe` and say what happens when it is gone, or add it to `Needs`"
)]
pub trait InNeeds<S, Me> {}
impl<S, Me> InNeeds<S, Me> for Is<1> {}

#[diagnostic::on_unimplemented(
    message = "`{S}` is in the `Needs` of `{Me}`, so it cannot be missing: use `send`"
)]
pub trait NotInNeeds<S, Me> {}
impl<S, Me> NotInNeeds<S, Me> for Is<0> {}

/// Some machine has `Unique<T>` in its `Needs`, so a second `T` is refused and `Unique<T>`
/// means the one machine there is.
#[diagnostic::on_unimplemented(
    message = "no machine has `Unique<{T}>` in its `Needs`, so nothing keeps a second `{T}` out and `Unique<{T}>` would pick one of several",
    label = "put `Unique<{T}>` in the `Needs` of the machine that relies on there being one, or use `Every<{T}>` or `send_to`"
)]
pub trait OneIsKept<T> {}
impl<T> OneIsKept<T> for Is<1> {}
