use alloc::sync::Arc;
use core::fmt;
use state_graph::{Machine, Running};

/// A machine inside a wired struct. Anyone may read it or build one in any state; only the
/// program steps it.
///
/// It holds an `Arc`, so a clone is a pointer copy however much state the machine carries.
///
/// The machine's shared data must not hold a `Cell`, a `RefCell` or a lock: those change
/// without a step, so the change would not show in the report, and a clone of the program
/// would share it.
pub struct Locked<M: Machine>(Arc<Running<M>>);

impl<M: Machine> Locked<M> {
    /// A machine in any state, for tests of plain functions and for restoring saved machines.
    /// The program never takes over a `Locked` that was made outside it when it starts a machine.
    pub fn at(state: M::State, shared: M::Shared) -> Self {
        Self(Arc::new(Running::new(state, shared)))
    }

    /// Only `deliver` calls this.
    pub(crate) fn step(&mut self) -> &mut Running<M>
    where
        Running<M>: Clone,
    {
        Arc::make_mut(&mut self.0)
    }

    /// The machine, for reading.
    pub fn get(&self) -> &Running<M> {
        &self.0
    }
}

impl<M: Machine> Clone for Locked<M> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<M: Machine> fmt::Debug for Locked<M>
where
    Running<M>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
