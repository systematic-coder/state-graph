/// The result of one transition: the machine moved, or it refused the input and stayed.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<S, R> {
    Moved(S),
    Refused(S, R),
}

impl<S, R> Step<S, R> {
    /// The state after the transition, whether it moved or was refused.
    pub fn into_state(self) -> S {
        match self {
            Step::Moved(state) | Step::Refused(state, _) => state,
        }
    }

    /// The refusal reason, if the input was refused.
    pub fn refusal(&self) -> Option<&R> {
        match self {
            Step::Moved(_) => None,
            Step::Refused(_, reason) => Some(reason),
        }
    }

    /// True if the machine moved to a new state.
    pub fn is_moved(&self) -> bool {
        matches!(self, Step::Moved(_))
    }
}

#[cfg(test)]
mod tests {
    use super::Step;

    #[test]
    fn into_state_returns_state_for_both_variants() {
        assert_eq!(Step::<u8, ()>::Moved(1).into_state(), 1);
        assert_eq!(Step::<u8, ()>::Refused(2, ()).into_state(), 2);
    }

    #[test]
    fn refusal_is_some_only_when_refused() {
        assert_eq!(Step::<u8, &str>::Moved(1).refusal(), None);
        assert_eq!(
            Step::<u8, &str>::Refused(2, "stale").refusal(),
            Some(&"stale")
        );
    }

    #[test]
    fn is_moved() {
        assert!(Step::<u8, ()>::Moved(1).is_moved());
        assert!(!Step::<u8, ()>::Refused(2, ()).is_moved());
    }
}
