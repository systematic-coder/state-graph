use crate::{Change, Machine, NoGiven, NoShared, Step};
use alloc::vec::Vec;

/// A machine that is running: its current state and shared data.
///
/// `apply_with` is the one call that steps and says what happened. It gives the row
/// function a working copy of the shared data and keeps that copy only when the
/// machine moves, so a refusal cannot change data. Nothing checks that a state given
/// to `new` is reachable from the machine's `start`.
pub struct Running<M: Machine> {
    state: M::State,
    shared: M::Shared,
}

/// What one input did.
#[must_use]
pub enum Applied<M: Machine> {
    /// The machine moved. `effects` are what the reactions returned for this move.
    Moved { effects: Vec<M::Effect> },
    /// The input was refused. State and shared data are as they were.
    Refused { reason: M::Refusal },
    /// The input was expected and changed nothing. State and shared data are as they were.
    Unchanged,
}

impl<M: Machine> Running<M> {
    /// Start from any state value, including a state with data.
    pub fn new(state: M::State, shared: M::Shared) -> Self {
        Self { state, shared }
    }

    pub fn state(&self) -> &M::State {
        &self.state
    }

    /// The shared data as seen in the current state: `None` in an `except` state.
    pub fn shared(&self) -> M::SharedNow<'_> {
        M::shared_now(&self.state, &self.shared)
    }

    /// Step with the given facts. On a move the state and shared data are replaced,
    /// after the reactions have seen both the old and the new.
    pub fn apply_with(&mut self, input: &M::Input, given: &M::Given) -> Applied<M> {
        let mut working = self.shared.clone();
        match M::transition_with(&self.state, &mut working, input, given) {
            Step::Moved(new) => {
                let effects = M::react_with(&Change {
                    event: input,
                    old: &self.state,
                    new: &new,
                    old_shared: &self.shared,
                    new_shared: M::shared_now(&new, &working),
                    given,
                });
                self.state = new;
                self.shared = working;
                Applied::Moved { effects }
            }
            Step::Refused(reason) => Applied::Refused { reason },
            Step::Unchanged => Applied::Unchanged,
        }
    }
}

impl<M: Machine> Clone for Running<M>
where
    M::State: Clone,
    M::Shared: Clone,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            shared: self.shared.clone(),
        }
    }
}

impl<M: Machine> core::fmt::Debug for Running<M>
where
    M::State: core::fmt::Debug,
    for<'a> M::SharedNow<'a>: core::fmt::Debug,
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Running")
            .field("state", &self.state)
            .field("shared", &self.shared())
            .finish()
    }
}

impl<M: Machine> core::fmt::Debug for Applied<M>
where
    M::Effect: core::fmt::Debug,
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Applied::Moved { effects } => {
                f.debug_struct("Moved").field("effects", effects).finish()
            }
            Applied::Refused { reason } => {
                f.debug_struct("Refused").field("reason", reason).finish()
            }
            Applied::Unchanged => f.write_str("Unchanged"),
        }
    }
}

impl<M: Machine<Shared = NoShared>> Running<M> {
    /// Start a machine that has no shared data. Given facts are passed per step, so they
    /// do not matter here.
    pub fn start(state: M::State) -> Self {
        Self::new(state, NoShared)
    }
}

impl<M: Machine<Given = NoGiven>> Running<M> {
    /// Step a machine that has no given facts.
    pub fn apply(&mut self, input: &M::Input) -> Applied<M> {
        self.apply_with(input, &NoGiven)
    }
}
