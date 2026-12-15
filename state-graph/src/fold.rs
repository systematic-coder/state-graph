//! Folding a batch of inputs through a step function, and settling a keyed cascade.
//!
//! These are plain loops over a step you already have. They have no effects and
//! read no clock, so they are pure given their closures.

use alloc::collections::{BTreeSet, VecDeque};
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
/// On a refusal the earlier steps are dropped, and `StoppedAt.state` is the last
/// moved state (or `start`), not the state the refusal handed back; the caller discards them. The tag
/// travels with its input and comes back in the result, so the caller can tell
/// which input moved or stopped.
pub fn fold_stop<S: Clone, I, R, T>(
    start: S,
    inputs: impl IntoIterator<Item = (T, I)>,
    mut step: impl FnMut(S, I) -> Step<S, R>,
) -> Result<Run<T, S>, StoppedAt<T, S, R>> {
    let mut steps: Vec<Stepped<T, S>> = Vec::new();
    for (at, (tag, input)) in inputs.into_iter().enumerate() {
        let before = steps.last().map_or(&start, |m| &m.new);
        match step(before.clone(), input) {
            Step::Moved(new) => steps.push(Stepped { at, tag, new }),
            Step::Refused(_, reason) => {
                let state = steps.pop().map_or(start, |m| m.new);
                return Err(StoppedAt {
                    at,
                    tag,
                    state,
                    reason,
                });
            }
        }
    }
    Ok(Run { start, steps })
}

/// Feed the inputs to `step` in order. A refused input is recorded and skipped;
/// the state carries on as the step returned it with the refusal
/// (`Step::Refused(state, _)`), and the fold goes on.
pub fn fold_skip<S: Clone, I, R, T>(
    start: S,
    inputs: impl IntoIterator<Item = (T, I)>,
    mut step: impl FnMut(S, I) -> Step<S, R>,
) -> (Run<T, S>, Vec<Skipped<T, R>>) {
    let mut steps: Vec<Stepped<T, S>> = Vec::new();
    let mut skipped: Vec<Skipped<T, R>> = Vec::new();
    let mut current = start.clone();
    for (at, (tag, input)) in inputs.into_iter().enumerate() {
        match step(current, input) {
            Step::Moved(new) => {
                steps.push(Stepped {
                    at,
                    tag,
                    new: new.clone(),
                });
                current = new;
            }
            Step::Refused(state, reason) => {
                skipped.push(Skipped { at, tag, reason });
                current = state;
            }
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

/// `settle` ran out of visits with keys still waiting. `key` is the next one it
/// would have visited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverCap<K> {
    pub key: K,
    /// The cap that was hit; it equals the number of visits made.
    pub cap: usize,
}

/// Visit keys first-in-first-out until none are waiting.
///
/// `K: Ord` gives a deterministic set of waiting keys; `Clone` lets a key be
/// both queued and recorded.
///
/// The queue starts with `start` (duplicates collapsed). `visit` gets the world
/// and a key. `Ok(next)` means the key moved: each key in `next` that is not
/// already waiting is queued, even if it was visited before, since a later change
/// can need a second visit. `Err(reason)` means refused: the key is recorded and
/// nothing follows from it. At most `cap` visits happen; if keys are still waiting
/// after that, the result is `OverCap`.
pub fn settle<W, K: Ord + Clone, R>(
    world: &mut W,
    start: impl IntoIterator<Item = K>,
    cap: usize,
    mut visit: impl FnMut(&mut W, &K) -> Result<Vec<K>, R>,
) -> Result<Settled<K, R>, OverCap<K>> {
    let mut queue: VecDeque<K> = VecDeque::new();
    let mut waiting: BTreeSet<K> = BTreeSet::new();
    for key in start {
        if waiting.insert(key.clone()) {
            queue.push_back(key);
        }
    }
    let mut order = Vec::new();
    let mut refused = Vec::new();
    while let Some(key) = queue.pop_front() {
        if order.len() == cap {
            return Err(OverCap { key, cap });
        }
        waiting.remove(&key);
        let result = visit(world, &key);
        order.push(key.clone());
        match result {
            Ok(next) => {
                for k in next {
                    if waiting.insert(k.clone()) {
                        queue.push_back(k);
                    }
                }
            }
            Err(reason) => refused.push((key, reason)),
        }
    }
    Ok(Settled { order, refused })
}
