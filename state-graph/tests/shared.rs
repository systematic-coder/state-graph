//! Shared data: declared once, changed only by a move, and absent in `except` states.

use proptest::prelude::*;
use state_graph::{machine, Applied, Machine, NoGiven, Running, Step};

mod counter {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct Counter {
        pub moves: u32,
        pub note: &'static str,
    }

    machine! {
        name: Tally;
        refusals: "app.tally";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy }
        inputs { Go, Stop, Poke }
        shared: Counter;

        start: Idle;
        final: [];

        transitions {
            Idle + Go   => Busy by start;
            Idle + Stop => refused(not_busy) by refuse_stop;
            Idle + Poke => refused(nothing);
            Busy + Go   => Busy by again;
            Busy + Stop => Idle;
            Busy + Poke => refused(nothing);
        }
    }

    fn start(_s: &Idle, _i: &Go, shared: &mut Counter) -> Result<IdleGo, IdleGoRefusal> {
        shared.moves += 1;
        Ok(IdleGo::Busy(Busy))
    }

    // Changes the shared data, then refuses: the change must not survive.
    fn refuse_stop(
        _s: &Idle,
        _i: &Stop,
        shared: &mut Counter,
    ) -> Result<IdleStop, IdleStopRefusal> {
        shared.moves += 100;
        shared.note = "changed before refusing";
        Err(IdleStopRefusal::NotBusy)
    }

    fn again(_s: &Busy, _i: &Go, shared: &mut Counter) -> Result<BusyGo, BusyGoRefusal> {
        shared.moves += 1;
        Ok(BusyGo::Busy(Busy))
    }

    #[test]
    fn rows_that_count_change_the_shared_data_on_a_move() {
        let mut run = Running::<Tally>::new(State::Idle(Idle), Counter::default());
        assert!(matches!(run.apply(&Input::Go(Go)), Applied::Moved { .. }));
        assert!(matches!(run.apply(&Input::Go(Go)), Applied::Moved { .. }));
        assert_eq!(run.state(), &State::Busy(Busy));
        assert_eq!(run.shared().moves, 2);
    }

    fn input() -> impl Strategy<Value = Input> {
        prop_oneof![
            Just(Input::Go(Go)),
            Just(Input::Stop(Stop)),
            Just(Input::Poke(Poke)),
        ]
    }

    proptest! {
        // `refuse_stop` changes its working copy before it refuses; nothing of that may survive.
        #[test]
        fn after_a_refusal_state_and_shared_data_are_what_they_were(
            inputs in prop::collection::vec(input(), 0..=60),
        ) {
            let mut run = Running::<Tally>::new(State::Idle(Idle), Counter::default());
            for input in inputs {
                let (state, shared) = (run.state().clone(), run.shared().clone());
                match run.apply(&input) {
                    Applied::Refused { .. } | Applied::Unchanged => {
                        prop_assert_eq!(run.state(), &state);
                        prop_assert_eq!(run.shared(), &shared);
                    }
                    Applied::Moved { .. } => {}
                }
            }
        }
    }

    #[test]
    fn graph_records_the_shared_declaration() {
        assert_eq!(Tally::GRAPH.shared, Some("Counter"));
        assert!(Tally::GRAPH.shared_except.is_empty());
    }

    #[test]
    fn refusal_leaves_shared_data() {
        let before = Counter {
            moves: 5,
            note: "kept",
        };
        let mut run = Running::<Tally>::new(State::Idle(Idle), before.clone());
        let applied = run.apply(&Input::Stop(Stop));
        assert!(matches!(
            applied,
            Applied::Refused {
                reason: Refusal::NotBusy
            }
        ));
        assert_eq!(run.shared(), &before);
        assert_eq!(run.state(), &State::Idle(Idle));
    }

    #[test]
    fn row_without_function_keeps_shared() {
        let start = Counter {
            moves: 3,
            note: "kept",
        };
        let mut run = Running::<Tally>::new(State::Busy(Busy), start.clone());
        assert!(matches!(
            run.apply(&Input::Stop(Stop)),
            Applied::Moved { .. }
        ));
        assert_eq!(run.state(), &State::Idle(Idle));
        assert_eq!(run.shared(), &start);
        assert!(matches!(
            run.apply(&Input::Poke(Poke)),
            Applied::Refused { .. }
        ));
        assert_eq!(run.shared(), &start);
    }

    #[test]
    fn transition_with_changes_the_copy_it_is_given() {
        // transition_with changes the copy it is handed; the caller decides whether to keep it.
        let mut working = Counter::default();
        let step =
            Tally::transition_with(&State::Idle(Idle), &mut working, &Input::Go(Go), &NoGiven);
        assert!(matches!(step, Step::Moved(State::Busy(_))));
        assert_eq!(working.moves, 1);
    }
}

mod gate {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Books {
        pub entries: u32,
    }

    machine! {
        name: Gate;
        refusals: "app.gate";
        derive: Debug, Clone, PartialEq;

        states { Open, Busy, Closed }
        inputs { Go }
        shared: Books except [Closed];

        start: Open;
        final: [Closed];

        transitions {
            Open   + Go => Busy by begin;
            Busy   + Go => Closed by finish;
            Closed + Go => refused(done);
        }
    }

    fn begin(_s: &Open, _i: &Go, books: &mut Books) -> Result<OpenGo, OpenGoRefusal> {
        books.entries += 1;
        Ok(OpenGo::Busy(Busy))
    }

    // Only enters `Closed`, which has no shared data: the data is read-only here.
    fn finish(_s: &Busy, _i: &Go, books: &Books) -> Result<BusyGo, BusyGoRefusal> {
        assert!(books.entries > 0);
        Ok(BusyGo::Closed(Closed))
    }

    #[test]
    fn the_row_entering_an_except_state_gets_the_data_but_the_new_value_is_none() {
        let old = Books { entries: 1 };
        let mut working = old.clone();
        let busy = State::Busy(Busy);
        // Before the move the data is readable.
        assert_eq!(Gate::shared_now(&busy, &working), Some(&old));
        let step = Gate::transition_with(&busy, &mut working, &Input::Go(Go), &NoGiven);
        let Step::Moved(new) = step else {
            panic!("expected a move into Closed");
        };
        assert_eq!(new, State::Closed(Closed));
        assert_eq!(working.entries, 1);
        assert_eq!(Gate::shared_now(&new, &working), None);
    }

    #[test]
    fn running_debug_prints_what_shared_returns() {
        let mut run = Running::<Gate>::new(State::Open(Open), Books { entries: 1 });
        assert_eq!(
            format!("{run:?}"),
            "Running { state: Open(Open), shared: Some(Books { entries: 1 }) }"
        );
        let _ = run.apply(&Input::Go(Go));
        let _ = run.apply(&Input::Go(Go));
        assert_eq!(
            format!("{run:?}"),
            "Running { state: Closed(Closed), shared: None }"
        );
    }

    #[test]
    fn graph_records_the_shared_declaration_and_its_except_list() {
        assert_eq!(Gate::GRAPH.shared, Some("Books"));
        assert_eq!(Gate::GRAPH.shared_except, &["Closed"]);
    }

    #[test]
    fn running_shared_is_none_after_the_move() {
        let mut run = Running::<Gate>::new(State::Open(Open), Books { entries: 0 });
        assert_eq!(run.shared(), Some(&Books { entries: 0 }));
        let _ = run.apply(&Input::Go(Go));
        assert_eq!(run.shared(), Some(&Books { entries: 1 }));
        let _ = run.apply(&Input::Go(Go));
        assert_eq!(run.state(), &State::Closed(Closed));
        assert_eq!(run.shared(), None);
        assert!(matches!(run.apply(&Input::Go(Go)), Applied::Refused { .. }));
    }
}

mod mixed {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Books {
        pub entries: u32,
    }

    machine! {
        name: Either;
        refusals: "app.either";
        derive: Debug, Clone, PartialEq;

        states { Open, Busy, Closed }
        inputs { Go, Stop }
        shared: Books except [Closed];

        start: Open;
        final: [Closed];

        transitions {
            Open   + Go   => Busy | Closed by choose;
            Open   + Stop => refused(no) | unchanged by nothing_to_stop;
            Busy   + Go   => Closed;
            Busy   + Stop => refused(no);
            Closed + Go   => refused(done);
            Closed + Stop => refused(done);
        }
    }

    // Can move to `Busy`, which has shared data, so it may write.
    fn choose(_s: &Open, _i: &Go, books: &mut Books) -> Result<OpenGo, OpenGoRefusal> {
        books.entries += 1;
        Ok(OpenGo::Busy(Busy))
    }

    // No target at all: keeps `&mut Books`.
    fn nothing_to_stop(
        _s: &Open,
        _i: &Stop,
        books: &mut Books,
    ) -> Result<OpenStop, OpenStopRefusal> {
        books.entries += 1;
        Ok(OpenStop::Unchanged)
    }

    #[test]
    fn a_row_that_can_also_move_to_a_state_with_data_may_write() {
        let mut run = Running::<Either>::new(State::Open(Open), Books { entries: 0 });
        let _ = run.apply(&Input::Go(Go));
        assert_eq!(run.shared(), Some(&Books { entries: 1 }));
    }
}
