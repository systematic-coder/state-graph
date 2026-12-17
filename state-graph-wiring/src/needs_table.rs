//! What the `Needs` of every machine type in the app say, worked out once at build time as
//! numbers. Names are looked up once, here; from then on types are positions in a list.
use crate::read::{Dep, Deps, Kind};
use crate::which::Who;

/// One machine type of the app: its full name, and what its `Needs` read.
pub struct Node {
    pub name: &'static str,
    pub needs: Deps,
}

const fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The position of the node with this name, or `N` when there is none.
const fn position<const N: usize>(nodes: &[Node; N], name: &str) -> usize {
    let mut i = 0;
    while i < N {
        if same_text(nodes[i].name, name) {
            return i;
        }
        i += 1;
    }
    N
}

/// What the needs of one type (the row) say about another (the column).
#[derive(Clone, Copy)]
pub struct Pair {
    /// 1 when `SameId` of the column type is in the row type's needs.
    pub same_id: u8,
    /// 1 when `Unique` of the column type is in the row type's needs.
    pub unique: u8,
}

/// The square table of pairs: `table[me][t]`.
pub const fn pairs<const N: usize>(nodes: &[Node; N]) -> [[Pair; N]; N] {
    let mut table = [[Pair {
        same_id: 0,
        unique: 0,
    }; N]; N];
    let mut me = 0;
    while me < N {
        let mut i = 0;
        while i < 4 {
            if let Some(Dep { name, kind }) = nodes[me].needs[i] {
                let t = position(nodes, name);
                if t < N {
                    match kind {
                        Kind::SameId => table[me][t].same_id = 1,
                        Kind::Unique => table[me][t].unique = 1,
                        Kind::Every => {}
                    }
                }
            }
            i += 1;
        }
        me += 1;
    }
    table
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
                name,
                kind: Kind::Unique,
            }) = nodes[me].needs[i]
            {
                let t = position(nodes, name);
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
                if let Some(Dep { name, .. }) = nodes[me].needs[i] {
                    let t = position(nodes, name);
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
