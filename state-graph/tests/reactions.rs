//! Reactions: functions that turn a move into effects, run in the listed order, only
//! when the machine moves.

use state_graph::{machine, Applied, Machine, Running};
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub total: u32,
}

/// What the `record` reaction saw, each field on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub event: String,
    pub old: String,
    pub new: String,
    pub old_total: u32,
    pub new_total: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finished;

thread_local! {
    /// Reaction calls made on this thread: each test runs on its own thread, so tests that run
    /// at the same time do not count each other's calls.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

mod gate {
    use super::*;

    machine! {
        name: Gate;
        refusals: "app.gate";
        derive: Debug, Clone, PartialEq;

        states { Idle, Counting { n: u32 }, Done }
        inputs { Start { by: u32 }, Add { by: u32 }, Finish, Note }
        shared: Count except [Done];
        reactions {
            record -> Seen;
            announce_finish -> Finished;
        }

        start: Idle;
        final: [Done];

        transitions {
            Idle + Start => Counting by start;
            Idle + [Add, Finish] => refused(not_started);
            Idle + Note => unchanged("nothing to note");
            Counting + Start => refused(started);
            Counting + Add => Counting by add;
            Counting + Finish => Done;
            Counting + Note => same;
            Done + [Start, Add, Finish, Note] => refused(done);
        }
    }

    fn start(_s: &Idle, i: &Start, count: &mut Count) -> Result<IdleStart, IdleStartRefusal> {
        count.total += i.by;
        Ok(IdleStart::Counting(Counting { n: i.by }))
    }

    fn add(s: &Counting, i: &Add, count: &mut Count) -> Result<CountingAdd, CountingAddRefusal> {
        count.total += i.by * 10;
        Ok(CountingAdd::Counting(Counting { n: s.n + i.by }))
    }

    fn record(c: &Change<'_>) -> Vec<Seen> {
        CALLS.with(|calls| calls.set(calls.get() + 1));
        vec![Seen {
            event: format!("{:?}", c.event),
            old: format!("{:?}", c.old),
            new: format!("{:?}", c.new),
            old_total: c.old_shared.total,
            new_total: c.new_shared.map(|count| count.total),
        }]
    }

    fn announce_finish(c: &Change<'_>) -> Vec<Finished> {
        if matches!(c.new, State::Done(_)) {
            vec![Finished]
        } else {
            vec![]
        }
    }

    fn fresh() -> Running<Gate> {
        Running::new(State::Idle(Idle), Count::default())
    }

    fn moved(run: &mut Running<Gate>, input: Input) -> Vec<Effect> {
        match run.apply(&input) {
            Applied::Moved { effects } => effects,
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn the_graph_lists_effects_and_reactions_in_order() {
        assert_eq!(Gate::GRAPH.effects, &["Seen", "Finished"]);
        assert_eq!(Gate::GRAPH.reactions, &["record", "announce_finish"]);
    }

    #[test]
    fn effects_follow_the_listed_order() {
        let mut run = fresh();
        let _ = moved(&mut run, Input::Start(Start { by: 1 }));
        let effects = moved(&mut run, Input::Finish(Finish));
        assert_eq!(effects.len(), 2);
        assert!(matches!(effects[0], Effect::Seen(_)));
        assert!(matches!(effects[1], Effect::Finished(_)));
        assert_eq!(Gate::effect_name(&effects[0]), "Seen");
        assert_eq!(Gate::effect_name(&effects[1]), "Finished");
    }

    #[test]
    fn reaction_sees_the_whole_change() {
        let mut run = fresh();
        let _ = moved(&mut run, Input::Start(Start { by: 3 }));
        // Counting { n: 3 }, total 3 -> add 4: Counting { n: 7 }, total 3 + 40.
        let effects = moved(&mut run, Input::Add(Add { by: 4 }));
        let Effect::Seen(seen) = &effects[0] else {
            panic!("expected Seen first");
        };
        assert_eq!(seen.event, "Add(Add { by: 4 })");
        assert_eq!(seen.old, "Counting(Counting { n: 3 })");
        assert_eq!(seen.new, "Counting(Counting { n: 7 })");
        assert_eq!(seen.old_total, 3);
        assert_eq!(seen.new_total, Some(43));
        assert_eq!(effects.len(), 1);
    }

    #[test]
    fn reaction_sees_except_state() {
        let mut run = fresh();
        let _ = moved(&mut run, Input::Start(Start { by: 5 }));
        let effects = moved(&mut run, Input::Finish(Finish));
        let Effect::Seen(seen) = &effects[0] else {
            panic!("expected Seen first");
        };
        // The new state has no shared data: the new value is None, the old one is readable.
        assert_eq!(seen.old_total, 5);
        assert_eq!(seen.new_total, None);
        assert_eq!(seen.new, "Done(Done)");
    }

    #[test]
    fn reaction_runs_after_same_move() {
        let mut run = fresh();
        let _ = moved(&mut run, Input::Start(Start { by: 2 }));
        let effects = moved(&mut run, Input::Note(Note));
        let Effect::Seen(seen) = &effects[0] else {
            panic!("expected Seen");
        };
        assert_eq!(seen.old, seen.new);
        assert_eq!(seen.event, "Note(Note)");
    }

    #[test]
    fn refusal_runs_no_reaction() {
        let mut run = fresh();
        let before = CALLS.with(Cell::get);
        assert!(matches!(
            run.apply(&Input::Add(Add { by: 1 })),
            Applied::Refused { .. }
        ));
        assert_eq!(CALLS.with(Cell::get), before);
    }

    #[test]
    fn unchanged_runs_no_reaction() {
        let mut run = fresh();
        let before = CALLS.with(Cell::get);
        assert!(matches!(run.apply(&Input::Note(Note)), Applied::Unchanged));
        assert_eq!(CALLS.with(Cell::get), before);
    }
}

mod reversed {
    use super::*;

    machine! {
        name: Flip;
        refusals: "app.flip";
        derive: Debug, Clone, PartialEq;

        states { A, B }
        inputs { Go }
        shared: Count;
        reactions {
            second -> Second;
            first -> First;
        }

        start: A;
        final: [];

        transitions {
            A + Go => B;
            B + Go => A;
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct First;
    #[derive(Clone, Debug, PartialEq)]
    pub struct Second;

    fn first(_c: &Change<'_>) -> Vec<First> {
        vec![First]
    }

    fn second(_c: &Change<'_>) -> Vec<Second> {
        vec![Second]
    }

    #[test]
    fn the_list_order_decides_not_the_function_names() {
        let mut run = Running::<Flip>::new(State::A(A), Count::default());
        let Applied::Moved { effects } = run.apply(&Input::Go(Go)) else {
            panic!("expected a move");
        };
        assert_eq!(effects, vec![Effect::Second(Second), Effect::First(First)]);
    }
}

mod none {
    use super::*;

    machine! {
        name: Quiet;
        refusals: "app.quiet";

        states { A, B }
        inputs { Go }

        start: A;
        final: [];

        transitions {
            A + Go => B;
            B + Go => A;
        }
    }

    #[test]
    fn a_machine_without_reactions_returns_no_effects() {
        let mut run = Running::<Quiet>::start(State::A(A));
        let Applied::Moved { effects } = run.apply(&Input::Go(Go)) else {
            panic!("expected a move");
        };
        assert!(effects.is_empty());
        assert!(Quiet::GRAPH.reactions.is_empty());
    }
}
