//! A value for each machine of one type.
use crate::support::*;
use state_graph_wiring::*;

fn runs() -> usize {
    CALL_VIEW_RUNS.with(core::cell::Cell::get)
}

fn row(title: &str, open: bool, asking_for_approval: bool) -> View {
    View {
        title: title.into(),
        open,
        asking_for_approval,
    }
}

fn started(calls: u32) -> Program<App> {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    for id in 1..=calls {
        let _ = program.send(&(), Event::Request(TurnId(1), CallId(id)));
    }
    program
}

#[test]
fn values_of_each_are_right_before_the_first_event_and_after_restored() {
    let program = Program::<App>::new();
    assert_eq!(program.value_of::<CallView>(&CallId(1)), None);
    assert_eq!(program.values_of::<CallView>().count(), 0);

    let (program, report) = Program::<App>::restored(&(), |out| {
        App::door(
            out,
            Event::Restore(TurnId(1), turn::State::Open(turn::Open)),
        );
        for id in [3, 1] {
            App::door(
                out,
                Event::RestoreCall(CallId(id), call::State::Running(call::Running)),
            );
        }
    });
    let rows: Vec<_> = program.values_of::<CallView>().collect();
    assert_eq!(
        rows,
        [
            (&CallId(1), &row("restored", true, false)),
            (&CallId(3), &row("restored", true, false)),
        ]
    );
    assert_eq!(
        program.value_of::<CallView>(&CallId(3)),
        Some(&row("restored", true, false))
    );
    assert_eq!(program.value_of::<CallView>(&CallId(2)), None);
    // restored machines are added machines
    assert_eq!(report.each_changed::<CallView>(), [CallId(1), CallId(3)]);
}

#[test]
fn a_row_reads_its_own_machine_and_the_machine_with_the_same_id() {
    let mut program = started(2);
    let report = program.send(&(), Event::Ask(CallId(2)));
    assert_eq!(report.each_changed::<CallView>(), [CallId(2)], "{report:?}");
    assert_eq!(
        program.value_of::<CallView>(&CallId(2)),
        Some(&row("t", true, true))
    );
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("t", true, false))
    );
    let report = program.send(&(), Event::Title(CallId(1), "more".into()));
    assert_eq!(report.each_changed::<CallView>(), [CallId(1)]);
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("more", true, false))
    );
}

#[test]
fn only_the_rows_that_differ_are_listed_in_id_order() {
    let mut program = started(5);
    let report = program.send_all(
        &(),
        [
            Event::Title(CallId(4), "four".into()),
            Event::Finish(CallId(2)),
            Event::Title(CallId(4), "four again".into()),
        ],
    );
    assert_eq!(
        report.each_changed::<CallView>(),
        [CallId(2), CallId(4)],
        "{report:?}"
    );
}

#[test]
fn a_row_that_changed_and_changed_back_is_not_listed() {
    let mut program = started(2);
    let report = program.send_all(
        &(),
        [
            Event::Title(CallId(1), "other".into()),
            Event::Title(CallId(1), "t".into()),
        ],
    );
    assert!(report.each_changed::<CallView>().is_empty(), "{report:?}");
    assert!(!report.computed_changed.contains(&"TitleBytes"));
}

#[test]
fn a_new_machine_is_listed_and_a_removed_one_has_no_value() {
    let mut program = started(2);
    let report = program.send(&(), Event::Request(TurnId(1), CallId(3)));
    assert_eq!(report.each_changed::<CallView>(), [CallId(3)]);

    let report = program.send_all(&(), [Event::End(TurnId(1)), Event::CloseTurn(TurnId(1))]);
    assert_eq!(report.removed::<Call>().len(), 3);
    assert!(report.each_changed::<CallView>().is_empty());
    assert_eq!(program.value_of::<CallView>(&CallId(1)), None);
    assert_eq!(program.values_of::<CallView>().count(), 0);
}

#[test]
fn an_id_used_again_in_one_call_gets_a_fresh_value_and_is_listed() {
    let mut program = started(1);
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("t", true, false))
    );
    // the call goes away with its turn and comes back with the same id and the same content
    let report = program.send_all(
        &(),
        [
            Event::End(TurnId(1)),
            Event::CloseTurn(TurnId(1)),
            Event::Begin(TurnId(2)),
            Event::Request(TurnId(2), CallId(1)),
        ],
    );
    assert_eq!(report.removed::<Call>(), [CallId(1)]);
    assert_eq!(report.added::<Call>(), [CallId(1)]);
    assert_eq!(report.each_changed::<CallView>(), [CallId(1)], "{report:?}");
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("t", true, false))
    );
}

#[test]
fn a_screen_that_erases_before_it_draws_shows_every_row() {
    let mut program = started(2);
    let mut screen: std::collections::BTreeMap<CallId, View> = program
        .values_of::<CallView>()
        .map(|(id, row)| (*id, row.clone()))
        .collect();
    // call 2 goes away for good; call 1 goes away and its id is used again
    let report = program.send_all(
        &(),
        [
            Event::End(TurnId(1)),
            Event::CloseTurn(TurnId(1)),
            Event::Begin(TurnId(2)),
            Event::Request(TurnId(2), CallId(1)),
        ],
    );
    for id in report.removed::<Call>() {
        screen.remove(id);
    }
    for id in report.each_changed::<CallView>() {
        if let Some(row) = program.value_of::<CallView>(id) {
            screen.insert(*id, row.clone());
        }
    }
    let shown: Vec<_> = screen.iter().collect();
    let held: Vec<_> = program.values_of::<CallView>().collect();
    assert_eq!(shown, held);
    assert_eq!(held.len(), 1);
}

#[test]
fn a_row_can_read_a_value_and_comes_after_it() {
    let mut program = started(3);
    let report = program.send(&(), Event::Request(TurnId(1), CallId(4)));
    // the fourth open call makes every row crowded
    assert_eq!(
        report.each_changed::<Crowd>(),
        [CallId(1), CallId(2), CallId(3), CallId(4)]
    );
    assert_eq!(
        program.value_of::<Crowd>(&CallId(2)),
        Some(&(CallId(2), true, true))
    );
    let report = program.send(&(), Event::Finish(CallId(4)));
    // the open count went back to three, so every row went back, and the finished one has
    // its own row
    assert_eq!(
        report.each_changed::<Crowd>(),
        [CallId(1), CallId(2), CallId(3), CallId(4)],
        "{report:?}"
    );
    assert_eq!(
        program.value_of::<Crowd>(&CallId(4)),
        Some(&(CallId(4), false, true))
    );
}

#[test]
fn a_call_that_changes_no_machine_works_no_row_out() {
    let mut program = started(10);
    let before = runs();
    let report = program.send(&(), Event::Grant(CallId(3)));
    assert!(report.each_changed::<CallView>().is_empty());
    assert_eq!(runs() - before, 0);
    let report = program.send(&(), Event::Title(CallId(3), "x".into()));
    assert_eq!(report.each_changed::<CallView>(), [CallId(3)]);
    assert_eq!(runs() - before, 10);
}

#[test]
fn a_send_all_works_each_row_out_once() {
    let mut program = started(10);
    let before = runs();
    let events: Vec<Event> = (1..=20)
        .map(|at| Event::Title(CallId(1), format!("title {at}")))
        .collect();
    let _ = program.send_all(&(), events);
    assert_eq!(runs() - before, 10);
}

#[test]
fn a_cloned_program_has_values_of_its_own() {
    let mut program = started(2);
    let copy = program.clone();
    let _ = program.send(&(), Event::Title(CallId(1), "changed".into()));
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("changed", true, false))
    );
    assert_eq!(
        copy.value_of::<CallView>(&CallId(1)),
        Some(&row("t", true, false))
    );
    let mut copy = copy;
    let _ = copy.send(&(), Event::Finish(CallId(2)));
    assert_eq!(
        copy.value_of::<CallView>(&CallId(2)),
        Some(&row("t", false, false))
    );
    assert_eq!(
        program.value_of::<CallView>(&CallId(2)),
        Some(&row("t", true, false))
    );
}

#[test]
fn a_stop_refreshes_the_rows_to_match_the_machines_as_left() {
    let mut stopped_somewhere = false;
    for steps in 0..8 {
        let mut program = Program::<App>::new();
        let _ = program.send(&(), Event::Begin(TurnId(1)));
        program.cap_steps(steps);
        let report = program.send_all(
            &(),
            [
                Event::Request(TurnId(1), CallId(1)),
                Event::Request(TurnId(1), CallId(2)),
            ],
        );
        stopped_somewhere |= report.stopped.is_some();
        let held: Vec<CallId> = program.values_of::<CallView>().map(|(id, _)| *id).collect();
        let there: Vec<CallId> = program.app().calls.iter().map(|(id, _)| *id).collect();
        assert_eq!(held, there, "steps {steps}: {report:?}");
        assert_eq!(
            report.each_changed::<CallView>(),
            there.as_slice(),
            "steps {steps}: {report:?}"
        );
    }
    assert!(stopped_somewhere);
}

#[test]
fn a_row_that_changed_before_a_stop_is_new_and_listed() {
    let mut program = started(1);
    program.cap_steps(0);
    let report = program.send_all(
        &(),
        [
            Event::Title(CallId(1), "before the stop".into()),
            Event::Request(TurnId(1), CallId(2)),
        ],
    );
    assert!(report.stopped.is_some(), "{report:?}");
    assert_eq!(report.each_changed::<CallView>(), [CallId(1)]);
    assert_eq!(
        program.value_of::<CallView>(&CallId(1)),
        Some(&row("before the stop", true, false))
    );
}

#[test]
fn the_report_shows_the_changed_rows() {
    let mut program = started(2);
    let report = program.send(&(), Event::Title(CallId(2), "x".into()));
    let text = format!("{report:?}");
    assert!(text.contains("CallView: [CallId(2)]"), "{text}");
    // no row of `Crowd` changed, so there is no line for it
    assert!(!text.contains("Crowd"), "{text}");
}
