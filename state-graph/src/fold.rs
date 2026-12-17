//! Folding a batch of inputs through a step function, and settling a keyed cascade.
//!
//! `settle` visits the smallest waiting key first, so `Ord` on the key is the
//! visit order. A visit of key `k` may queue only keys greater than `k`; give each
//! key `(depth, id)`, where depth is the longest-path depth from the roots, and
//! every key is visited once, after everything it reads.
//!
//! These are plain loops over a step you already have. They have no effects and
//! read no clock, so they are pure given their closures.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::Step;

/// One input that moved the state. `at` is its index in the input sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stepped<T, S> {
    pub at: usize,
    pub tag: T,
    pub new: S,
}

/// The start state and every step that moved, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run<T, S> {
    pub start: S,
    pub steps: Vec<Stepped<T, S>>,
}

impl<T, S> Run<T, S> {
    /// Each step as `(old, tag, new)`. The old state of step 0 is `start`; the old
    /// state of step `i` is the new state of step `i - 1`.
    pub fn pairs(&self) -> impl Iterator<Item = (&S, &T, &S)> {
        let olds = core::iter::once(&self.start).chain(self.steps.iter().map(|m| &m.new));
        olds.zip(self.steps.iter())
            .map(|(old, m)| (old, &m.tag, &m.new))
    }
}

/// The input that stopped a `fold_stop`. `state` is the state before that input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoppedAt<T, S, R> {
    pub at: usize,
    pub tag: T,
    pub state: S,
    pub reason: R,
}

/// An input that `fold_skip` refused and went on past.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped<T, R> {
    pub at: usize,
    pub tag: T,
    pub reason: R,
}

/// Feed the inputs to `step` in order and stop at the first refusal.
///
/// `step` gets the current state by reference and the input. A move replaces the
/// state; an `Unchanged` answer keeps it, goes on, and is recorded nowhere.
///
/// On a refusal the earlier steps are dropped, and `StoppedAt.state` is the last
/// moved state (or `start`); the caller discards them. The tag travels with its input
/// and comes back in the result, so the caller can tell which input moved or stopped.
pub fn fold_stop<S, I, R, T>(
    start: S,
    inputs: impl IntoIterator<Item = (T, I)>,
    mut step: impl FnMut(&S, I) -> Step<S, R>,
) -> Result<Run<T, S>, StoppedAt<T, S, R>> {
    let mut steps: Vec<Stepped<T, S>> = Vec::new();
    for (at, (tag, input)) in inputs.into_iter().enumerate() {
        let before = steps.last().map_or(&start, |m| &m.new);
        match step(before, input) {
            Step::Moved(new) => steps.push(Stepped { at, tag, new }),
            Step::Refused(reason) => {
                let state = steps.pop().map_or(start, |m| m.new);
                return Err(StoppedAt {
                    at,
                    tag,
                    state,
                    reason,
                });
            }
            Step::Unchanged => {}
        }
    }
    Ok(Run { start, steps })
}

/// Feed the inputs to `step` in order. A refused input is recorded and skipped, and
/// the state stays as it was. An `Unchanged` answer keeps the state too, and is
/// recorded in neither list.
pub fn fold_skip<S: Clone, I, R, T>(
    start: S,
    inputs: impl IntoIterator<Item = (T, I)>,
    mut step: impl FnMut(&S, I) -> Step<S, R>,
) -> (Run<T, S>, Vec<Skipped<T, R>>) {
    let mut steps: Vec<Stepped<T, S>> = Vec::new();
    let mut skipped: Vec<Skipped<T, R>> = Vec::new();
    let mut current = start.clone();
    for (at, (tag, input)) in inputs.into_iter().enumerate() {
        match step(&current, input) {
            Step::Moved(new) => {
                steps.push(Stepped {
                    at,
                    tag,
                    new: new.clone(),
                });
                current = new;
            }
            Step::Refused(reason) => skipped.push(Skipped { at, tag, reason }),
            Step::Unchanged => {}
        }
    }
    (Run { start, steps }, skipped)
}

/// The result of `settle`: every visit in order, and the keys that were refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled<K, R> {
    pub order: Vec<K>,
    pub refused: Vec<(K, R)>,
}

/// `settle` ran out of visits with keys still waiting. `key` is the smallest
/// waiting key, the next one it would have visited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverCap<K> {
    pub key: K,
    /// The cap that was hit; it equals the number of visits made.
    pub cap: usize,
}

/// Visit the smallest waiting key until none are waiting.
///
/// `Ord` on `K` is the visit order. `Clone` lets a key be both waiting and
/// recorded. Seed order does not matter: seeds sort, and duplicates collapse.
///
/// Contract: a visit of key `k` may queue only keys strictly greater than `k`.
/// For a dependency graph, give each key `(depth, id)`, where depth is the
/// longest-path depth from the roots (greater than the depth of every key it
/// reads). Then each key is visited once, after all of its changed inputs.
/// Breaking the contract is not an error and does not panic: the smaller or
/// equal key is simply visited again, so extra visits happen and a key can run
/// while an input is stale. A cycle always breaks it and ends at the cap.
///
/// `visit` gets the world and a key. `Ok(next)` means the key moved: each key in
/// `next` that is not already waiting is queued, even if it was visited before.
/// `Err(reason)` means refused: the key is recorded and nothing follows from it.
/// At most `cap` visits happen; if keys are still waiting after that, the result
/// is `OverCap` naming the smallest waiting key.
pub fn settle<W, K: Ord + Clone, R>(
    world: &mut W,
    start: impl IntoIterator<Item = K>,
    cap: usize,
    mut visit: impl FnMut(&mut W, &K) -> Result<Vec<K>, R>,
) -> Result<Settled<K, R>, OverCap<K>> {
    let mut waiting: BTreeSet<K> = start.into_iter().collect();
    let mut order = Vec::new();
    let mut refused = Vec::new();
    while let Some(key) = waiting.pop_first() {
        if order.len() == cap {
            return Err(OverCap { key, cap });
        }
        let result = visit(world, &key);
        order.push(key.clone());
        match result {
            Ok(next) => {
                waiting.extend(next);
            }
            Err(reason) => refused.push((key, reason)),
        }
    }
    Ok(Settled { order, refused })
}
