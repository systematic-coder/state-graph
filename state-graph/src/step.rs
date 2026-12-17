/// The result of one transition: the machine moved, refused the input, or changed nothing.
///
/// A refusal carries only its reason: the state stays with the caller, so a refusal
/// cannot change it.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<S, R> {
    /// The machine moved to this state.
    Moved(S),
    /// The input was wrong or too late. Nothing changed.
    Refused(R),
    /// The input was expected and there was nothing to do. Nothing changed.
    Unchanged,
}

impl<S, R> Step<S, R> {
    /// The refusal reason, if the input was refused.
    pub fn refusal(&self) -> Option<&R> {
        match self {
            Step::Refused(reason) => Some(reason),
            Step::Moved(_) | Step::Unchanged => None,
        }
    }

    /// True if the machine moved to a new state.
    pub fn is_moved(&self) -> bool {
        matches!(self, Step::Moved(_))
    }

    /// True if the input was expected and changed nothing.
    pub fn is_unchanged(&self) -> bool {
        matches!(self, Step::Unchanged)
    }
}

#[cfg(test)]
mod tests {
    use super::Step;

    #[test]
    fn refusal_is_some_only_when_refused() {
        assert_eq!(Step::<u8, &str>::Moved(1).refusal(), None);
        assert_eq!(Step::<u8, &str>::Unchanged.refusal(), None);
        assert_eq!(Step::<u8, &str>::Refused("stale").refusal(), Some(&"stale"));
    }

    #[test]
    fn is_moved_only_when_moved() {
        assert!(Step::<u8, ()>::Moved(1).is_moved());
        assert!(!Step::<u8, ()>::Refused(()).is_moved());
        assert!(!Step::<u8, ()>::Unchanged.is_moved());
    }

    #[test]
    fn is_unchanged_only_when_unchanged() {
        assert!(Step::<u8, ()>::Unchanged.is_unchanged());
        assert!(!Step::<u8, ()>::Moved(1).is_unchanged());
        assert!(!Step::<u8, ()>::Refused(()).is_unchanged());
    }
}
