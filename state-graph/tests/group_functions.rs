//! One function for several states: a group that names a function may choose between targets,
//! stay (`same`), or answer `unchanged`. The function never sees the state.

#![allow(clippy::expect_used)]

use state_graph::{machine, Applied, Machine, Running};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Facts {
    pub kind: u8,
    pub tries: u32,
    pub offered: Vec<u8>,
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Noted;

mod grouped {
    use super::*;

    machine! {
        name: Setup;
        refusals: "app.setup";
        derive: Debug, Clone, PartialEq;

        states { Choosing, Passphrase { shown: bool }, KeyFailed, Done }
        inputs { UseKey { kind: u8 }, Ask, Finish, Fail }
        shared: Facts except [Done];
        reactions { note -> Noted; }

        start: Choosing;
        final: [Done];

        transitions {
            [Choosing, Passphrase, KeyFailed] + UseKey => Choosing | Passphrase | refused(not_offered) by use_key;
            [Choosing, Passphrase, KeyFailed] + Ask => same | unchanged by ask_other_device;
            [Choosing, Passphrase, KeyFailed] + Finish => Done;
            [Choosing, Passphrase, KeyFailed] + Fail => KeyFailed;
            Done + [UseKey, Ask, Finish, Fail] => refused(done);
        }
    }

    fn use_key(i: &UseKey, facts: &mut Facts) -> Result<UseKeyResult, UseKeyRefusal> {
        facts.tries += 1;
        if !facts.offered.contains(&i.kind) {
            return Err(UseKeyRefusal::NotOffered);
        }
        facts.kind = i.kind;
        Ok(if i.kind > 1 {
            UseKeyResult::Passphrase(Passphrase { shown: false })
        } else {
            UseKeyResult::Choosing(Choosing)
        })
    }

    fn ask_other_device(
        _i: &Ask,
        facts: &mut Facts,
    ) -> Result<AskOtherDeviceResult, AskOtherDeviceRefusal> {
        facts.tries += 1;
        Ok(if facts.ready {
            AskOtherDeviceResult::Same
        } else {
            AskOtherDeviceResult::Unchanged
        })
    }

    fn note(_c: &Change<'_>) -> Vec<Noted> {
        vec![Noted]
    }

    pub fn states() -> Vec<State> {
        vec![
            State::Choosing(Choosing),
            State::Passphrase(Passphrase { shown: true }),
            State::KeyFailed(KeyFailed),
        ]
    }

    pub fn facts() -> Facts {
        Facts {
            offered: vec![1, 2],
            ..Facts::default()
        }
    }

    #[test]
    fn a_group_with_targets_moves_from_every_state_and_changes_shared_data() {
        for state in states() {
            let mut run = Running::<Setup>::new(state.clone(), facts());
            assert!(matches!(
                run.apply(&Input::UseKey(UseKey { kind: 1 })),
                Applied::Moved { .. }
            ));
            assert_eq!(run.state(), &State::Choosing(Choosing), "from {state:?}");
            assert_eq!(run.shared().expect("shared data").kind, 1);
            assert_eq!(run.shared().expect("shared data").tries, 1);

            let mut run = Running::<Setup>::new(state.clone(), facts());
            assert!(matches!(
                run.apply(&Input::UseKey(UseKey { kind: 2 })),
                Applied::Moved { .. }
            ));
            assert_eq!(
                run.state(),
                &State::Passphrase(Passphrase { shown: false }),
                "from {state:?}"
            );
            assert_eq!(run.shared().expect("shared data").kind, 2);
        }
    }

    #[test]
    fn a_refusal_from_a_group_function_changes_neither_state_nor_shared_data() {
        for state in states() {
            let mut run = Running::<Setup>::new(state.clone(), facts());
            match run.apply(&Input::UseKey(UseKey { kind: 9 })) {
                Applied::Refused { reason } => assert_eq!(reason, Refusal::NotOffered),
                other => panic!("expected a refusal from {state:?}, got {other:?}"),
            }
            assert_eq!(run.state(), &state);
            assert_eq!(run.shared().expect("shared data"), &facts());
        }
    }

    #[test]
    fn same_runs_the_reactions_and_keeps_shared_changes() {
        for state in states() {
            let ready = Facts {
                ready: true,
                ..facts()
            };
            let mut run = Running::<Setup>::new(state.clone(), ready);
            let Applied::Moved { effects } = run.apply(&Input::Ask(Ask)) else {
                panic!("same is a move, from {state:?}");
            };
            assert!(matches!(effects.as_slice(), [Effect::Noted(Noted)]));
            assert_eq!(run.state(), &state);
            assert_eq!(run.shared().expect("shared data").tries, 1);
        }
    }

    #[test]
    fn unchanged_runs_nothing_and_drops_shared_changes() {
        for state in states() {
            let mut run = Running::<Setup>::new(state.clone(), facts());
            assert!(matches!(run.apply(&Input::Ask(Ask)), Applied::Unchanged));
            assert_eq!(run.state(), &state);
            assert_eq!(run.shared().expect("shared data"), &facts());
        }
    }

    #[test]
    fn a_target_that_is_one_of_the_groups_states_is_an_ordinary_move() {
        let mut run = Running::<Setup>::new(State::Passphrase(Passphrase { shown: true }), facts());
        let _ = run.apply(&Input::UseKey(UseKey { kind: 2 }));
        // The same kind of state, but the function's new value: `shown` is rebuilt.
        assert_eq!(run.state(), &State::Passphrase(Passphrase { shown: false }));
    }
}

/// The same table written row by row: its graph is the grouped table's graph.
mod by_row {
    use super::*;

    machine! {
        name: Setup;
        refusals: "app.setup";
        derive: Debug, Clone, PartialEq;

        states { Choosing, Passphrase { shown: bool }, KeyFailed, Done }
        inputs { UseKey { kind: u8 }, Ask, Finish, Fail }
        shared: Facts except [Done];
        reactions { note -> Noted; }

        start: Choosing;
        final: [Done];

        transitions {
            Choosing + UseKey => Choosing | Passphrase | refused(not_offered) by a;
            Passphrase + UseKey => Choosing | Passphrase | refused(not_offered) by b;
            KeyFailed + UseKey => Choosing | Passphrase | refused(not_offered) by c;
            Choosing + Ask => same | unchanged by d;
            Passphrase + Ask => same | unchanged by e;
            KeyFailed + Ask => same | unchanged by f;
            Choosing + Finish => Done;
            Passphrase + Finish => Done;
            KeyFailed + Finish => Done;
            Choosing + Fail => KeyFailed;
            Passphrase + Fail => KeyFailed;
            KeyFailed + Fail => KeyFailed;
            Done + UseKey => refused(done);
            Done + Ask => refused(done);
            Done + Finish => refused(done);
            Done + Fail => refused(done);
        }
    }

    fn a(
        _s: &Choosing,
        _i: &UseKey,
        _f: &mut Facts,
    ) -> Result<ChoosingUseKey, ChoosingUseKeyRefusal> {
        Err(ChoosingUseKeyRefusal::NotOffered)
    }
    fn b(
        _s: &Passphrase,
        _i: &UseKey,
        _f: &mut Facts,
    ) -> Result<PassphraseUseKey, PassphraseUseKeyRefusal> {
        Err(PassphraseUseKeyRefusal::NotOffered)
    }
    fn c(
        _s: &KeyFailed,
        _i: &UseKey,
        _f: &mut Facts,
    ) -> Result<KeyFailedUseKey, KeyFailedUseKeyRefusal> {
        Err(KeyFailedUseKeyRefusal::NotOffered)
    }
    fn d(_i: &Ask, _f: &mut Facts) -> Result<DResult, DRefusal> {
        Ok(DResult::Same)
    }
    fn e(_i: &Ask, _f: &mut Facts) -> Result<EResult, ERefusal> {
        Ok(EResult::Same)
    }
    fn f(_i: &Ask, _f: &mut Facts) -> Result<FResult, FRefusal> {
        Ok(FResult::Same)
    }
    fn note(_c: &Change<'_>) -> Vec<Noted> {
        vec![Noted]
    }

    /// The rows as the graph lists them, except the function's name: written row by row, each
    /// row has a function of its own.
    fn rows(graph: &state_graph::Graph) -> Vec<String> {
        graph
            .rows
            .iter()
            .map(|r| {
                format!(
                    "{} + {} => {:?} | {:?} | {:?} | by {}",
                    r.state,
                    r.input,
                    r.targets,
                    r.refusals,
                    r.unchanged,
                    r.function.is_some()
                )
            })
            .collect()
    }

    #[test]
    fn the_graph_equals_the_table_written_row_by_row() {
        assert_eq!(rows(grouped::Setup::GRAPH), rows(Setup::GRAPH));
        assert_eq!(rows(Setup::GRAPH).len(), 16);
    }
}

/// `same | unchanged by f` for a single state, and targets with `unchanged`.
mod single_state {
    use super::*;

    machine! {
        name: Page;
        refusals: "app.page";
        derive: Debug, Clone, PartialEq;

        states { Showing, Gone }
        inputs { Refresh, Close }
        shared: Facts;
        reactions { note -> Noted; }

        start: Showing;
        final: [Gone];

        transitions {
            Showing + Refresh => same | unchanged by refresh;
            Showing + Close => Gone;
            Gone + [Refresh, Close] => refused(gone);
        }
    }

    fn refresh(_i: &Refresh, facts: &mut Facts) -> Result<RefreshResult, RefreshRefusal> {
        facts.tries += 1;
        Ok(if facts.tries % 2 == 1 {
            RefreshResult::Same
        } else {
            RefreshResult::Unchanged
        })
    }

    fn note(_c: &Change<'_>) -> Vec<Noted> {
        vec![Noted]
    }

    #[test]
    fn same_runs_effects_and_unchanged_does_not_and_drops_shared_changes() {
        let mut run = Running::<Page>::new(State::Showing(Showing), Facts::default());
        let Applied::Moved { effects } = run.apply(&Input::Refresh(Refresh)) else {
            panic!("the first refresh stays and moves");
        };
        assert_eq!(effects.len(), 1);
        assert_eq!(run.shared().tries, 1);
        assert!(matches!(
            run.apply(&Input::Refresh(Refresh)),
            Applied::Unchanged
        ));
        assert_eq!(run.shared().tries, 1);
        assert_eq!(run.state(), &State::Showing(Showing));
    }
}

/// Targets next to `unchanged` and a refusal, in machines with no `shared`, with `given`, and
/// with a function that only enters a state that has no shared data.
mod forms {
    use super::*;

    mod bare {
        use super::*;

        machine! {
            name: Bare;
            refusals: "app.bare";
            derive: Debug, Clone, PartialEq;

            states { A, B { n: u8 }, C }
            inputs { Go }

            start: A;
            final: [C];

            transitions {
                [A, B] + Go => B | C | unchanged | refused(stuck) by go;
                C + Go => refused(done);
            }
        }

        fn go(_i: &Go) -> Result<GoResult, GoRefusal> {
            Ok(GoResult::B(B { n: 3 }))
        }

        #[test]
        fn a_machine_without_shared_data_gives_the_function_the_input_alone() {
            let step = Bare::transition(&State::A(A), &Input::Go(Go));
            assert_eq!(step, state_graph::Step::Moved(State::B(B { n: 3 })));
            let step = Bare::transition(&State::B(B { n: 0 }), &Input::Go(Go));
            assert_eq!(step, state_graph::Step::Moved(State::B(B { n: 3 })));
        }
    }

    mod with_given {
        use super::*;

        machine! {
            name: Gated;
            refusals: "app.gated";
            derive: Debug, Clone, PartialEq;

            states { A, B, C }
            inputs { Go, Hop }
            shared: Facts except [C];
            given { open: bool }

            start: A;
            final: [C];

            transitions {
                [A, B] + Go => C | unchanged | refused(shut) by go;
                C + Go => refused(done);
                A + Hop => B;
                B + Hop => A;
                C + Hop => refused(done);
            }
        }

        // `C` has no shared data, so the function is only given `&Facts`.
        fn go(_i: &Go, facts: &Facts, given: &Given) -> Result<GoResult, GoRefusal> {
            if facts.ready {
                Ok(GoResult::Unchanged)
            } else if given.open {
                Ok(GoResult::C(C))
            } else {
                Err(GoRefusal::Shut)
            }
        }

        #[test]
        fn given_facts_and_a_read_only_shared_reach_the_function() {
            let open = Given { open: true };
            let shut = Given { open: false };
            for state in [State::A(A), State::B(B)] {
                let mut run = Running::<Gated>::new(state.clone(), Facts::default());
                assert!(matches!(
                    run.apply_with(&Input::Go(Go), &shut),
                    Applied::Refused { .. }
                ));
                assert!(matches!(
                    run.apply_with(&Input::Go(Go), &open),
                    Applied::Moved { .. }
                ));
                assert_eq!(run.state(), &State::C(C));
                let mut run = Running::<Gated>::new(
                    state,
                    Facts {
                        ready: true,
                        ..Facts::default()
                    },
                );
                assert!(matches!(
                    run.apply_with(&Input::Go(Go), &open),
                    Applied::Unchanged
                ));
            }
        }
    }

    mod same_with_given {
        use super::*;

        machine! {
            name: Counted;
            refusals: "app.counted";
            derive: Debug, Clone, PartialEq;

            states { A, B }
            inputs { Tick, Swap }
            shared: Facts;
            given { limit: u32 }

            start: A;
            final: [];

            transitions {
                [A, B] + Tick => same | unchanged by tick;
                A + Swap => B;
                B + Swap => A;
            }
        }

        fn tick(_i: &Tick, facts: &mut Facts, given: &Given) -> Result<TickResult, TickRefusal> {
            facts.tries += 1;
            Ok(if facts.tries <= given.limit {
                TickResult::Same
            } else {
                TickResult::Unchanged
            })
        }

        #[test]
        fn same_or_unchanged_with_given() {
            let given = Given { limit: 1 };
            let mut run = Running::<Counted>::new(State::B(B), Facts::default());
            assert!(matches!(
                run.apply_with(&Input::Tick(Tick), &given),
                Applied::Moved { .. }
            ));
            assert!(matches!(
                run.apply_with(&Input::Tick(Tick), &given),
                Applied::Unchanged
            ));
            assert_eq!(run.shared().tries, 1);
        }
    }
}
