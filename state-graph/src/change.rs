use crate::Machine;

/// Everything a reaction sees about one move: the input, the state and shared data
/// before and after, and the given facts.
///
/// The fields are named so that old and new cannot be swapped.
pub struct Change<'a, M: Machine + 'a> {
    pub event: &'a M::Input,
    pub old: &'a M::State,
    pub new: &'a M::State,
    pub old_shared: &'a M::Shared,
    /// `&Shared`, or `Option<&Shared>` for a machine that lists `except` states,
    /// where it is `None` in them.
    pub new_shared: M::SharedNow<'a>,
    pub given: &'a M::Given,
}
