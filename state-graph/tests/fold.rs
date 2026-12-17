//! Folding a batch and settling a cascade.
#![allow(clippy::unwrap_used)]

use state_graph::{
    fold_skip, fold_stop, machine, settle, Machine, OverCap, Skipped, Step, Stepped, StoppedAt,
};

// A counter step: odd inputs are refused, even ones add.
fn add_even(s: &u32, i: u32) -> Step<u32, &'static str> {
    if i % 2 == 1 {
        Step::Refused("odd")
    } else {
        Step::Moved(s + i)
    }
}

#[test]
fn fold_stop_all_moved() {
    let run = fold_stop(0, [("a", 2), ("b", 4), ("c", 6)], add_even).unwrap();
    assert_eq!(run.start, 0);
    assert_eq!(
        run.steps,
        vec![
            Stepped {
                at: 0,
                tag: "a",
                new: 2
            },
            Stepped {
                at: 1,
                tag: "b",
                new: 6
            },
            Stepped {
                at: 2,
                tag: "c",
                new: 12
            },
        ]
    );
    let pairs: Vec<_> = run.pairs().map(|(o, t, n)| (*o, *t, *n)).collect();
    assert_eq!(pairs, vec![(0, "a", 2), (2, "b", 6), (6, "c", 12)]);
}

#[test]
fn fold_stop_refusal_in_the_middle() {
    let err = fold_stop(0, [("a", 2), ("b", 3), ("c", 4)], add_even).unwrap_err();
    assert_eq!(
        err,
        StoppedAt {
            at: 1,
            tag: "b",
            state: 2,
            reason: "odd"
        }
    );
}

#[test]
fn fold_stop_refusal_at_index_zero() {
    let err = fold_stop(7, [("a", 1), ("b", 2)], add_even).unwrap_err();
    assert_eq!(
        err,
        StoppedAt {
            at: 0,
            tag: "a",
            state: 7,
            reason: "odd"
        }
    );
}

#[test]
fn fold_stop_empty_input() {
    let run = fold_stop(5, Vec::<(&str, u32)>::new(), add_even).unwrap();
    assert_eq!(run.start, 5);
    assert!(run.steps.is_empty());
    assert_eq!(run.pairs().count(), 0);
}

#[test]
fn fold_skip_keeps_old_state_and_interleaves_indices() {
    let (run, skipped) = fold_skip(0, [("a", 2), ("b", 3), ("c", 4), ("d", 5)], add_even);
    assert_eq!(
        run.steps,
        vec![
            Stepped {
                at: 0,
                tag: "a",
                new: 2
            },
            Stepped {
                at: 2,
                tag: "c",
                new: 6
            },
        ]
    );
    assert_eq!(
        skipped,
        vec![
            Skipped {
                at: 1,
                tag: "b",
                reason: "odd"
            },
            Skipped {
                at: 3,
                tag: "d",
                reason: "odd"
            },
        ]
    );
    let pairs: Vec<_> = run.pairs().map(|(o, t, n)| (*o, *t, *n)).collect();
    assert_eq!(pairs, vec![(0, "a", 2), (2, "c", 6)]);
}

#[test]
fn fold_skip_empty_and_all_refused() {
    let (run, skipped) = fold_skip(1, Vec::<(&str, u32)>::new(), add_even);
    assert!(run.steps.is_empty() && skipped.is_empty());
    let (run, skipped) = fold_skip(1, [("a", 1), ("b", 3)], add_even);
    assert!(run.steps.is_empty());
    assert_eq!(skipped.len(), 2);
}

mod toggle {
    use super::*;

    machine! {
        name: Toggle;
        refusals: "app.toggle";
        derive: Debug, Clone, PartialEq;

        states { Off, TurningOn, On, TurningOff }
        inputs { Tap, Saved, Failed }

        start: Off;
        final: [];

        transitions {
            Off        + Tap    => TurningOn;
            Off        + Saved  => refused(not_saving);
            Off        + Failed => refused(not_saving);
            TurningOn  + Tap    => refused(busy);
            TurningOn  + Saved  => On;
            TurningOn  + Failed => Off;
            On         + Tap    => TurningOff;
            On         + Saved  => refused(not_saving);
            On         + Failed => refused(not_saving);
            TurningOff + Tap    => refused(busy);
            TurningOff + Saved  => Off;
            TurningOff + Failed => On;
        }
    }

    #[test]
    fn a_real_machine_is_the_step() {
        let inputs = [
            ("tap", Input::Tap(Tap)),
            ("saved", Input::Saved(Saved)),
            ("tap2", Input::Tap(Tap)),
        ];
        let run = fold_stop(State::Off(Off), inputs, |s, i| Toggle::transition(s, &i)).unwrap();
        assert_eq!(run.steps.len(), 3);
        assert_eq!(run.steps[2].new, State::TurningOff(TurningOff));

        let inputs = [("tap", Input::Tap(Tap)), ("tap again", Input::Tap(Tap))];
        let err = fold_stop(State::Off(Off), inputs, |s, i| Toggle::transition(s, &i)).unwrap_err();
        assert_eq!(err.at, 1);
        assert_eq!(err.state, State::TurningOn(TurningOn));

        let inputs = [("tap", Input::Tap(Tap)), ("tap again", Input::Tap(Tap))];
        let (run, skipped) = fold_skip(State::Off(Off), inputs, |s, i| Toggle::transition(s, &i));
        assert_eq!(run.steps.len(), 1);
        assert_eq!(skipped.len(), 1);
    }
}

// settle: the world is a log of visited keys; edges say what each key queues.
fn edges(key: &char) -> Vec<char> {
    match key {
        'A' => vec!['B', 'C'],
        'B' => vec!['D'],
        'C' => vec!['D'],
        _ => vec![],
    }
}

#[test]
fn settle_chain_visits_each_once_in_order() {
    let mut world = ();
    let out = settle(&mut world, ['A'], 10, |_, k| {
        Ok::<_, ()>(match k {
            'A' => vec!['B'],
            'B' => vec!['C'],
            _ => vec![],
        })
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C']);
    assert!(out.refused.is_empty());
}

#[test]
fn settle_diamond_visits_d_once() {
    let mut world = ();
    let out = settle(&mut world, ['A'], 10, |_, k| Ok::<_, ()>(edges(k))).unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C', 'D']);
}

#[test]
fn settle_visits_a_key_after_everything_it_reads() {
    // A->B, A->D, B->C, C->D: D reads A and C, so it must wait for C.
    let mut log: Vec<char> = Vec::new();
    let mut d_saw_c = Vec::new();
    let out = settle(&mut log, ['A'], 10, |w, k| {
        w.push(*k);
        Ok::<_, ()>(match k {
            'A' => vec!['B', 'D'],
            'B' => vec!['C'],
            'C' => vec!['D'],
            _ => {
                d_saw_c.push(w.contains(&'C'));
                vec![]
            }
        })
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C', 'D']);
    assert_eq!(out.order.len(), 4);
    assert_eq!(d_saw_c, vec![true]);
}

#[test]
fn settle_requeues_a_key_after_its_visit() {
    // C queues B, which is smaller than C: that breaks the contract on purpose,
    // so B is visited a second time. Each key queues only on its first visit.
    let mut log: Vec<char> = Vec::new();
    let out = settle(&mut log, ['A'], 10, |w, k| {
        let first = !w.contains(k);
        w.push(*k);
        Ok::<_, ()>(match (k, first) {
            ('A', _) => vec!['B'],
            ('B', true) => vec!['C'],
            ('C', true) => vec!['B'],
            _ => vec![],
        })
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C', 'B']);
}

#[test]
fn settle_seed_order_does_not_matter() {
    let mut world = ();
    let out = settle(&mut world, ['C', 'A', 'B'], 10, |_, _| Ok::<_, ()>(vec![])).unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C']);
}

#[test]
fn settle_revisits_a_smaller_key_queued_later() {
    // B queues A, which is smaller: contract broken on purpose, not a cycle.
    let mut world = ();
    let out = settle(&mut world, ['A', 'B'], 10, |_, k| {
        Ok::<_, ()>(match k {
            'B' => vec!['A'],
            _ => vec![],
        })
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'A']);
}

#[test]
fn settle_refusal_records_key_and_queues_nothing() {
    let mut world = ();
    let out = settle(&mut world, ['A'], 10, |_, k| match k {
        'A' => Ok(vec!['B', 'C']),
        'B' => Err("no"),
        'C' => Ok(vec!['E']),
        _ => Ok(vec![]),
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B', 'C', 'E']);
    assert_eq!(out.refused, vec![('B', "no")]);
}

#[test]
fn settle_cap_names_the_next_key() {
    let mut world = ();
    let err = settle(&mut world, ['A'], 2, |_, k| {
        Ok::<_, ()>(match k {
            'A' => vec!['B'],
            'B' => vec!['C'],
            _ => vec![],
        })
    })
    .unwrap_err();
    assert_eq!(err, OverCap { key: 'C', cap: 2 });
}

#[test]
fn settle_cap_exact_fit_is_ok() {
    let mut world = ();
    let out = settle(&mut world, ['A', 'B'], 2, |_, _| Ok::<_, ()>(vec![])).unwrap();
    assert_eq!(out.order.len(), 2);
}

#[test]
fn settle_cycle_hits_the_cap() {
    let mut world = 0usize;
    let err = settle(&mut world, ['A'], 10, |w, k| {
        *w += 1;
        Ok::<_, ()>(vec![if *k == 'A' { 'B' } else { 'A' }])
    })
    .unwrap_err();
    assert_eq!(err.cap, 10);
    assert_eq!(err.key, 'A');
    assert_eq!(world, 10);
}

#[test]
fn settle_duplicate_seeds_are_collapsed() {
    let mut world = ();
    let out = settle(&mut world, ['A', 'B', 'A', 'B'], 10, |_, _| {
        Ok::<_, ()>(vec![])
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'B']);
}

#[test]
fn settle_later_visit_sees_earlier_mutation() {
    let mut world: Vec<u8> = Vec::new();
    let out = settle(&mut world, [1u8, 2, 3], 10, |w, k| {
        let seen = w.len() as u8;
        w.push(*k * 10 + seen);
        Ok::<_, ()>(vec![])
    })
    .unwrap();
    assert_eq!(out.order, vec![1, 2, 3]);
    assert_eq!(world, vec![10, 21, 32]);
}

#[test]
fn fold_stop_state_is_last_moved() {
    let err = fold_stop(0, [("a", 2), ("b", 3)], add_even).unwrap_err();
    assert_eq!(err.state, 2);
    let err = fold_stop(7, [("a", 3)], add_even).unwrap_err();
    assert_eq!(err.state, 7);
}

#[test]
fn fold_skip_keeps_state_across_a_refusal() {
    let (run, skipped) = fold_skip(0, [("a", 2), ("b", 3), ("c", 4)], add_even);
    assert_eq!(skipped.len(), 1);
    assert_eq!(run.steps[1].new, 6);
}

// Zero is expected and changes nothing; odd is refused; the rest add.
fn add_even_zero_unchanged(s: &u32, i: u32) -> Step<u32, &'static str> {
    if i == 0 {
        Step::Unchanged
    } else {
        add_even(s, i)
    }
}

#[test]
fn unchanged_is_in_neither_list() {
    let inputs = [("a", 2), ("b", 0), ("c", 3), ("d", 0), ("e", 4)];
    let (run, skipped) = fold_skip(0, inputs, add_even_zero_unchanged);
    assert_eq!(
        run.steps,
        vec![
            Stepped {
                at: 0,
                tag: "a",
                new: 2
            },
            Stepped {
                at: 4,
                tag: "e",
                new: 6
            },
        ]
    );
    assert_eq!(
        skipped,
        vec![Skipped {
            at: 2,
            tag: "c",
            reason: "odd"
        }]
    );

    let run = fold_stop(0, [("a", 2), ("b", 0), ("c", 4)], add_even_zero_unchanged).unwrap();
    assert_eq!(run.steps.len(), 2);
    assert_eq!(run.steps[1].new, 6);
    assert_eq!(run.pairs().count(), 2);
}

#[test]
fn fold_skip_trailing_refusal() {
    let (run, skipped) = fold_skip(0, [("a", 2), ("b", 3)], add_even);
    assert_eq!(run.steps.len(), 1);
    assert_eq!(
        skipped,
        vec![Skipped {
            at: 1,
            tag: "b",
            reason: "odd"
        }]
    );
}

#[test]
fn fold_stop_does_not_call_step_after_the_first_refusal() {
    let mut calls = 0;
    let _ = fold_stop(0, [("a", 2), ("b", 3), ("c", 4), ("d", 6)], |s, i| {
        calls += 1;
        add_even(s, i)
    });
    assert_eq!(calls, 2);
}

#[test]
fn non_copy_tags_come_back() {
    let err = fold_stop(0, [("a".to_string(), 3)], add_even).unwrap_err();
    assert_eq!(err.tag, "a".to_string());
    let (_, skipped) = fold_skip(0, [("b".to_string(), 3)], add_even);
    assert_eq!(skipped[0].tag, "b".to_string());
}

#[test]
fn settle_cap_zero() {
    let mut world = ();
    let out = settle(&mut world, Vec::<char>::new(), 0, |_, _| {
        Ok::<_, ()>(vec![])
    })
    .unwrap();
    assert!(out.order.is_empty());
    let err = settle(&mut world, ['A', 'B'], 0, |_, _| Ok::<_, ()>(vec![])).unwrap_err();
    assert_eq!(err, OverCap { key: 'A', cap: 0 });
}

#[test]
fn settle_refused_key_counts_toward_the_cap() {
    let mut world = ();
    let err = settle(&mut world, ['A', 'B'], 1, |_, _| Err::<Vec<char>, _>("no")).unwrap_err();
    assert_eq!(err, OverCap { key: 'B', cap: 1 });
}

#[test]
fn settle_same_key_twice_in_next_is_visited_once() {
    let mut world = ();
    let out = settle(&mut world, ['A'], 10, |_, k| {
        Ok::<_, ()>(if *k == 'A' { vec!['X', 'X'] } else { vec![] })
    })
    .unwrap();
    assert_eq!(out.order, vec!['A', 'X']);
}

#[test]
fn settle_long_ring_hits_the_cap_without_recursion() {
    let mut world = ();
    let err = settle(&mut world, [0u32], 100_000, |_, k| {
        Ok::<_, ()>(vec![(*k + 1) % 1000])
    })
    .unwrap_err();
    assert_eq!(err.cap, 100_000);
    assert_eq!(err.key, 0);
}
