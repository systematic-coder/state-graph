//! What the `Needs` of every machine type in the app say, worked out once at build time as
//! numbers. Types are positions in the app's list, so nothing here compares text.
use crate::read::{Dep, Deps, Kind};
use crate::which::Who;

/// One machine type of the app: its full name, and what its `Needs` read.
pub struct Node {
    pub name: &'static str,
    pub needs: Deps,
    /// Where the machine type that starts it stands; `None` when an event from outside does.
    pub starter: Option<usize>,
    /// Whether it says (`MAY_OUTLIVE`) that it may live on after its starter.
    pub outlives: bool,
    /// Whether `MAY_OUTLIVE` is `Some("")`: it says it may live on and does not say why.
    pub no_reason: bool,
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

/// For each pair of types (the reader, then the type read), 1 when the reader has `kind` of
/// that type in its needs. The derive reads the answers through one named constant, which the
/// compiler works out once.
const fn grid<const N: usize>(nodes: &[Node; N], kind: Kind) -> [[u8; N]; N] {
    let mut out = [[0u8; N]; N];
    let mut me = 0;
    while me < N {
        let mut at = 0;
        while at < N {
            out[me][at] = reads(&nodes[me].needs, at, kind);
            at += 1;
        }
        me += 1;
    }
    out
}

/// The pairs where `SameId` is in the needs.
pub const fn same_id_grid<const N: usize>(nodes: &[Node; N]) -> [[u8; N]; N] {
    grid(nodes, Kind::SameId)
}

/// The pairs where `Unique` (1) or `Parent` (2), or both (3), are in the needs. One number for
/// both, because each fact the compiler has to work out for every pair of types costs build time.
pub const fn unique_and_parent_grid<const N: usize>(nodes: &[Node; N]) -> [[u8; N]; N] {
    let unique = grid(nodes, Kind::Unique);
    let parent = grid(nodes, Kind::Parent);
    let mut out = [[0u8; N]; N];
    let mut me = 0;
    while me < N {
        let mut at = 0;
        while at < N {
            out[me][at] = unique[me][at] + 2 * parent[me][at];
            at += 1;
        }
        me += 1;
    }
    out
}

/// Which types are named by a `Unique` anywhere in the needs, or in what a value reads: a
/// second machine of such a type is refused.
pub const fn only_one<const N: usize, const K: usize>(
    nodes: &[Node; N],
    values: &[Deps; K],
) -> [bool; N] {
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
    // a value that reads `MayBeMissing<Unique<T>>` relies on there being one, as a need does
    let mut value = 0;
    while value < K {
        let mut i = 0;
        while i < 4 {
            if let Some(Dep {
                at,
                kind: Kind::Unique,
            }) = values[value][i]
            {
                if at < N {
                    ones[at] = true;
                }
            }
            i += 1;
        }
        value += 1;
    }
    ones
}

/// What a value reads of other values: the other reads are left out, so that `levels`,
/// `reads_itself` and `in_a_circle` serve the values too when each value is a node whose
/// needs are these.
pub const fn only_values(reads: &Deps) -> Deps {
    let mut out: Deps = [None; 4];
    let mut i = 0;
    while i < 4 {
        if let Some(Dep {
            at,
            kind: Kind::Value,
        }) = reads[i]
        {
            out[i] = Some(Dep {
                at,
                kind: Kind::Value,
            });
        }
        i += 1;
    }
    out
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

/// Which types read their own type in their needs, as a `SameId`, `Unique` or `Every`.
pub const fn reads_itself<const N: usize>(nodes: &[Node; N]) -> [bool; N] {
    reads_itself_as(nodes, false)
}

const fn reads_itself_as<const N: usize>(nodes: &[Node; N], parent: bool) -> [bool; N] {
    let mut out = [false; N];
    let mut me = 0;
    while me < N {
        let mut i = 0;
        while i < 4 {
            if let Some(Dep { at, kind }) = nodes[me].needs[i] {
                if at == me && (kind as u8 == Kind::Parent as u8) == parent {
                    out[me] = true;
                }
            }
            i += 1;
        }
        me += 1;
    }
    out
}

/// Whether `me` needs the type at `at` in a way that ends it with that machine: anything but
/// `Every`, which only counts them.
const fn needs_to_live(nodes_needs: &Deps, at: usize) -> bool {
    let mut i = 0;
    while i < 4 {
        if let Some(Dep { at: dep, kind }) = nodes_needs[i] {
            if dep == at && kind as u8 != Kind::Every as u8 {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// What is wrong with how each type is started, as a number the derive turns into a sentence:
/// 0 nothing; 1 its parent is of its own type; 2 a machine starts it and it neither needs that
/// machine nor says why not; 3 it says it may outlive a starter it needs; 4 it says it may
/// outlive a starter and is started from outside; 5 its full name is another type's;
/// 6 it names two parents of one type, though `HasParent` can answer with one only.
pub const fn start_faults<const N: usize>(nodes: &[Node; N]) -> [u8; N] {
    let own_parent = reads_itself_as(nodes, true);
    let clash = names_clash(nodes);
    let mut out = [0u8; N];
    let mut me = 0;
    while me < N {
        out[me] = if own_parent[me] {
            1
        } else if clash[me] {
            5
        } else if nodes[me].no_reason {
            7
        } else if two_parents_of_one_type(&nodes[me].needs) {
            6
        } else {
            match nodes[me].starter {
                Some(starter) => {
                    let needs = needs_to_live(&nodes[me].needs, starter);
                    if nodes[me].outlives && needs {
                        3
                    } else if !nodes[me].outlives && !needs {
                        2
                    } else {
                        0
                    }
                }
                None => {
                    if nodes[me].outlives {
                        4
                    } else {
                        0
                    }
                }
            }
        };
        me += 1;
    }
    out
}

/// Whether `Parent` of one type stands twice among these reads.
const fn two_parents_of_one_type(deps: &Deps) -> bool {
    let mut i = 0;
    while i < 4 {
        if let Some(Dep {
            at,
            kind: Kind::Parent,
        }) = deps[i]
        {
            let mut j = i + 1;
            while j < 4 {
                if let Some(Dep {
                    at: other,
                    kind: Kind::Parent,
                }) = deps[j]
                {
                    if other == at {
                        return true;
                    }
                }
                j += 1;
            }
        }
        i += 1;
    }
    false
}

/// Which types share their full name with another type of the app.
const fn names_clash<const N: usize>(nodes: &[Node; N]) -> [bool; N] {
    let mut out = [false; N];
    let mut a = 0;
    while a < N {
        let mut b = a + 1;
        while b < N {
            if same_text(nodes[a].name.as_bytes(), nodes[b].name.as_bytes()) {
                out[a] = true;
                out[b] = true;
            }
            b += 1;
        }
        a += 1;
    }
    out
}

const fn same_text(a: &[u8], b: &[u8]) -> bool {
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
    message = "`SameId<{T}>` and `Parent<{T}>` do not work from `{Self}`: the door (`Outside`) and `on_end` (`Nothing`) have no living machine to start from, and for any other sender the app `{A}` must have a field `Machines<{T}>`",
    label = "at the door and in `on_end` write `send::<Every<{T}>>`, `send_to::<{T}>` with the id you hold, or `send_maybe::<Unique<{T}>>` when something names `Unique<{T}>`"
)]
pub trait Facts<A, T>: Who {
    /// This machine's own type, so its id can be asked for through the bound.
    type Me: crate::HoldsMachine;
    fn id(id: &Self::MyId) -> &<Self::Me as crate::HoldsMachine>::Id;
    /// `Is<1>` when `SameId<T>` is in this machine's needs.
    type SameIdNeeded;
}

/// Whether `Unique<T>` and `Parent<T>` are in the needs: `Is<0>` neither, `Is<1>` `Unique`,
/// `Is<2>` `Parent`, `Is<3>` both. The door and an ending machine have it too: for them neither
/// is ever needed.
pub trait UniqueParentFact<A, T>: Who {
    type Needed;
}

#[diagnostic::on_unimplemented(
    message = "`{S}` is not in the `Needs` of `{Me}`, so it may be missing: use `send_maybe` and say what happens when it is gone",
    label = "a machine that has it in its `Needs` can use `send`; the door and `on_end` have no `Needs`"
)]
pub trait InNeeds<S, Me> {}
impl<S, Me> InNeeds<S, Me> for Is<1> {}
impl<S, Me> InNeeds<S, Me> for Is<3> {}

#[diagnostic::on_unimplemented(
    message = "`{S}` is in the `Needs` of `{Me}`, so it cannot be missing: use `send`"
)]
pub trait NotInNeeds<S, Me> {}
impl<S, Me> NotInNeeds<S, Me> for Is<0> {}
impl<S, Me> NotInNeeds<S, Me> for Is<2> {}

/// Some machine has `Unique<T>` in its `Needs`, or some value in its `Reads`, so a second `T` is
/// refused and `Unique<T>` means the one machine there is.
#[diagnostic::on_unimplemented(
    message = "no machine has `Unique<{T}>` in its `Needs`, and no value has it in its `Reads`, so nothing keeps a second `{T}` out and `Unique<{T}>` would pick one of several",
    label = "put `Unique<{T}>` in the `Needs` of the machine that relies on there being one, or use `Every<{T}>` or `send_to`"
)]
pub trait OneIsKept<T> {}
impl<T> OneIsKept<T> for Is<1> {}

/// `Parent<T>` is in the needs of the machine that sends, so it has such a parent.
#[diagnostic::on_unimplemented(
    message = "`Parent<{T}>` is not in the `Needs` of `{Me}`, so it has no such parent: a machine adds it to its `Needs`; the door and `on_end` have no parent",
    label = "`send_maybe::<Parent<..>>` is for a machine whose `Needs` has the parent"
)]
pub trait ParentIsNeeded<T, Me> {}
impl<T, Me> ParentIsNeeded<T, Me> for Is<2> {}
impl<T, Me> ParentIsNeeded<T, Me> for Is<3> {}
