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
/// when it reads none. A type that reads its own type is left out of its own level. When the
/// needs go in a circle the numbers stop at the number of types and mean nothing: the build
/// fails on `in_a_circle` first.
pub const fn levels<const N: usize>(nodes: &[Node; N]) -> [usize; N] {
    let mut level = [0usize; N];
    let mut again = true;
    let mut fuel = N + 2;
    while again && fuel > 0 {
        fuel -= 1;
        again = false;
        let mut me = 0;
        while me < N {
            let mut i = 0;
            while i < 4 {
                if let Some(Dep { at, .. }) = nodes[me].needs[i] {
                    if at < N && at != me && level[me] <= level[at] && level[me] < N {
                        level[me] = level[at] + 1;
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

/// Which types read their own type in their needs.
pub const fn reads_itself<const N: usize>(nodes: &[Node; N]) -> [bool; N] {
    let mut out = [false; N];
    let mut me = 0;
    while me < N {
        let mut i = 0;
        while i < 4 {
            if let Some(Dep { at, .. }) = nodes[me].needs[i] {
                if at == me {
                    out[me] = true;
                }
            }
            i += 1;
        }
        me += 1;
    }
    out
}

/// Whether `me` reads a type that is still in `alive` (not itself).
const fn reads_alive<const N: usize>(nodes: &[Node; N], alive: &[bool; N], me: usize) -> bool {
    let mut i = 0;
    while i < 4 {
        if let Some(Dep { at, .. }) = nodes[me].needs[i] {
            if at < N && at != me && alive[at] {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Which types stand in a circle of needs (a type that reads its own type does not count here).
/// Types that read nothing in the circle are taken away, then types that nothing in the circle
/// reads; what is left is the circle, and the types lying between circles.
pub const fn in_a_circle<const N: usize>(nodes: &[Node; N]) -> [bool; N] {
    let mut alive = [true; N];
    let mut again = true;
    while again {
        again = false;
        let mut me = 0;
        while me < N {
            if alive[me] && !reads_alive(nodes, &alive, me) {
                alive[me] = false;
                again = true;
            }
            me += 1;
        }
    }
    again = true;
    while again {
        again = false;
        let mut me = 0;
        while me < N {
            if alive[me] {
                let mut read = false;
                let mut other = 0;
                while other < N {
                    if alive[other] && other != me && reads_dep(nodes, other, me) {
                        read = true;
                    }
                    other += 1;
                }
                if !read {
                    alive[me] = false;
                    again = true;
                }
            }
            me += 1;
        }
    }
    alive
}

/// Whether `reader` reads the type at `at`.
const fn reads_dep<const N: usize>(nodes: &[Node; N], reader: usize, at: usize) -> bool {
    let mut i = 0;
    while i < 4 {
        if let Some(dep) = nodes[reader].needs[i] {
            if dep.at == at {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A number written into a type, so a bound can ask for "needed" or "not needed".
pub struct Is<const N: u8>;

/// What the needs say about a pair of machine types. Written by `#[derive(Wiring)]` for every
/// pair. It is not written for `Outside` and `Nothing`: they are not living machines, and the
/// words that start from a living machine ask for this trait.
#[diagnostic::on_unimplemented(
    message = "`SameId<{T}>` cannot be used by `{Self}`: `{T}` is not a machine of the app `{A}`, or `{Self}` is not a living machine (the door and `on_end` hold no id of their own)",
    label = "at the door and in `on_end` use `Every`, `Unique`, or `send_to` with the id you hold"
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
    message = "`{S}` is not in the `Needs` of `{Me}`, so it may be missing: use `send_maybe` and say what happens when it is gone",
    label = "a machine that has it in its `Needs` can use `send`; the door and `on_end` have no `Needs`"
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
