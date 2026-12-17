//! Given facts: the caller supplies them for each step; rows and reactions see the same
//! snapshot.

use state_graph::{machine, Applied, Machine, Running};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub limit: u32,
}

mod limited {
    use super::*;

    machine! {
        name: Limited;
        refusals: "app.limited";
        derive: Debug, Clone, PartialEq;

        states { Counting, Full, Closed }
        inputs { Tick, Note, Poke, Shut }
        shared: Count except [Closed];
        given { limit: u32, label: String }
        reactions { see -> Seen; }

        start: Counting;
        final: [Closed];

        transitions {
            Counting + Tick => Counting | Full by tick;
            Counting + Note => same | refused(too_many) by note;
            Full + Note => same | refused(too_many) by note_full;
            Counting + Poke => unchanged("quiet");
            Full + [Tick, Poke] => refused(full);
            Counting + Shut => Closed by shut;
            Full + Shut => Closed by shut_full;
            Closed + [Tick, Note, Poke, Shut] => refused(closed);
        }
    }

    fn tick(
        _s: &Counting,
        _i: &Tick,
        count: &mut Count,
        given: &Given,
    ) -> Result<CountingTick, CountingTickRefusal> {
        count.n += 1;
        Ok(if count.n >= given.limit {
            CountingTick::Full(Full)
        } else {
            CountingTick::Counting(Counting)
        })
    }

    fn note(_i: &Note, count: &mut Count, given: &Given) -> Result<(), NoteRefusal> {
        if count.n >= given.limit {
            return Err(NoteRefusal::TooMany);
        }
        count.n += 1;
        Ok(())
    }

    fn note_full(_i: &Note, _count: &mut Count, _given: &Given) -> Result<(), NoteFullRefusal> {
        Err(NoteFullRefusal::TooMany)
    }

    /// Read-only shared data: the only target is an except state.
    fn shut(
        _s: &Counting,
        _i: &Shut,
        count: &Count,
        given: &Given,
    ) -> Result<CountingShut, CountingShutRefusal> {
        assert_eq!(given.label, "now");
        assert!(count.n < 100);
        Ok(CountingShut::Closed(Closed))
    }

    fn shut_full(
        _s: &Full,
        _i: &Shut,
        _count: &Count,
        _given: &Given,
    ) -> Result<FullShut, FullShutRefusal> {
        Ok(FullShut::Closed(Closed))
    }

    fn see(c: &Change<'_>) -> Vec<Seen> {
        vec![Seen {
            limit: c.given.limit,
        }]
    }

    fn given(limit: u32) -> Given {
        Given {
            limit,
            label: "now".to_string(),
        }
    }

    fn fresh() -> Running<Limited> {
        Running::new(State::Counting(Counting), Count::default())
    }

    #[test]
    fn row_sees_given() {
        let mut run = fresh();
        let step = run.apply_with(&Input::Tick(Tick), &given(2));
        assert!(matches!(step, Applied::Moved { .. }));
        assert!(matches!(run.state(), State::Counting(_)));
        let _ = run.apply_with(&Input::Tick(Tick), &given(2));
        assert!(matches!(run.state(), State::Full(_)));
    }

    #[test]
    fn row_and_reaction_share_one_snapshot() {
        let mut run = fresh();
        let Applied::Moved { effects } = run.apply_with(&Input::Tick(Tick), &given(7)) else {
            panic!("expected a move");
        };
        assert_eq!(effects, vec![Effect::Seen(Seen { limit: 7 })]);
    }

    #[test]
    fn a_same_group_function_sees_given() {
        let mut run = fresh();
        assert!(matches!(
            run.apply_with(&Input::Note(Note), &given(1)),
            Applied::Moved { .. }
        ));
        assert_eq!(run.shared().map(|count| count.n), Some(1));
        assert!(matches!(
            run.apply_with(&Input::Note(Note), &given(1)),
            Applied::Refused { .. }
        ));
    }

    #[test]
    fn read_only_rows_see_given() {
        let mut run = fresh();
        assert!(matches!(
            run.apply_with(&Input::Shut(Shut), &given(1)),
            Applied::Moved { .. }
        ));
        assert!(matches!(run.state(), State::Closed(_)));
    }

    #[test]
    fn rows_without_a_function_ignore_given() {
        let mut run = fresh();
        assert!(matches!(
            run.apply_with(&Input::Poke(Poke), &given(1)),
            Applied::Unchanged
        ));
    }

    #[test]
    fn the_graph_lists_given_facts() {
        assert_eq!(Limited::GRAPH.given, &["limit", "label"]);
    }

    #[test]
    fn given_is_clone_and_partial_eq() {
        assert_eq!(given(3).clone(), given(3));
        assert_ne!(given(3), given(4));
    }

    #[test]
    fn given_built_through_an_alias() {
        fn build<M: Machine>(make: impl Fn() -> M::Given) -> M::Given {
            make()
        }
        type G = <Limited as Machine>::Given;
        let built: G = build::<Limited>(|| G {
            limit: 1,
            label: "a".to_string(),
        });
        assert_eq!(built.limit, 1);
    }
}

mod bare {
    use super::*;

    machine! {
        name: Bare;
        refusals: "app.bare";
        derive: Debug, Clone, PartialEq;

        states { A, B }
        inputs { Go }
        given { depth: usize }

        start: A;
        final: [];

        transitions {
            A + Go => B by go;
            B + Go => A;
        }
    }

    fn go(_s: &A, _i: &Go, given: &Given) -> Result<AGo, AGoRefusal> {
        assert_eq!(given.depth, 3);
        Ok(AGo::B(B))
    }

    #[test]
    fn a_machine_with_given_and_no_shared_data_works() {
        let mut run = Running::<Bare>::new(State::A(A), state_graph::NoShared);
        assert!(matches!(
            run.apply_with(&Input::Go(Go), &Given { depth: 3 }),
            Applied::Moved { .. }
        ));
        assert!(Bare::transition_with(
            &State::B(B),
            &mut state_graph::NoShared,
            &Input::Go(Go),
            &Given { depth: 0 }
        )
        .refusal()
        .is_none());
    }
}
