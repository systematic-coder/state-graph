//! Values worked out from machines and from other values.
use crate::support::*;
use state_graph_diagram::assert_file_current;
use state_graph_wiring::*;

fn running() -> call::State {
    call::State::Running(call::Running)
}

fn open_turn() -> turn::State {
    turn::State::Open(turn::Open)
}

fn runs() -> usize {
    OPEN_COUNT_RUNS.with(core::cell::Cell::get)
}

/// A program with one turn and `calls` running calls, built by `restored`.
fn with_calls(calls: u32) -> Program<App> {
    let (program, _) = Program::<App>::restored(&(), |out| {
        App::door(out, Event::Restore(TurnId(1), open_turn()));
        for id in 1..=calls {
            App::door(out, Event::RestoreCall(CallId(id), running()));
        }
    });
    program
}

#[test]
fn a_value_is_right_before_any_event() {
    let program = Program::<App>::new();
    assert_eq!(program.value::<OpenCount>(), &0);
    assert_eq!(program.value::<Idle>(), &true);
    assert_eq!(program.value::<StatusText>(), "no turn");
    assert_eq!(program.value::<Headline>(), "no turn, 0 open");
}

#[test]
fn values_are_right_after_restored() {
    let program = with_calls(3);
    assert_eq!(program.value::<OpenCount>(), &3);
    assert_eq!(program.value::<Idle>(), &false);
    assert_eq!(program.value::<Headline>(), "turn \"\" is open, 3 open");
}

#[test]
fn a_machine_that_needs_any_call_ends_with_the_last_call() {
    let mut program = with_calls(2);
    let _ = program.send(&(), Event::Watch(WatchId(1)));
    assert!(program.app().watches.contains(&WatchId(1)));
    let first = program.send(&(), Event::Cancel(CallId(1)));
    assert!(first.removed::<Watch>().is_empty(), "{first:?}");
    // the calls stay in the app, finished, so the last one is removed with the turn
    let report = program.send_all(&(), [Event::End(TurnId(1)), Event::CloseTurn(TurnId(1))]);
    assert_eq!(report.removed::<Watch>(), &[WatchId(1)], "{report:?}");
    assert_eq!(report.removed::<Call>().len(), 2, "{report:?}");
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_value_can_read_something_that_may_not_exist() {
    let mut program = Program::<App>::new();
    assert_eq!(program.value::<StatusText>(), "no turn");
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    assert_eq!(program.value::<StatusText>(), "turn \"\" is open");
    let _ = program.send(&(), Event::Rename(TurnId(1), "work".into()));
    assert_eq!(program.value::<StatusText>(), "turn \"work\" is open");
    let _ = program.send(&(), Event::End(TurnId(1)));
    assert_eq!(program.value::<StatusText>(), "turn \"work\" is ending");
    let report = program.send(&(), Event::CloseTurn(TurnId(1)));
    assert_eq!(report.removed::<Turn>(), &[TurnId(1)]);
    assert_eq!(program.value::<StatusText>(), "no turn");
}

#[test]
fn a_value_that_reads_values_is_ordered_after_them_and_worked_out_once() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    // the app lists the headline first, and it still comes after the values it reads
    let report = program.send(&(), Event::Request(TurnId(1), CallId(1)));
    assert_eq!(
        report.computed_changed,
        ["OpenCount", "TitleBytes", "Headline", "Idle"],
        "{report:?}"
    );
    assert_eq!(program.value::<Headline>(), "turn \"\" is open, 1 open");
    assert_eq!(program.value::<Idle>(), &false);
}

#[test]
fn a_value_is_listed_in_the_order_it_is_worked_out() {
    let mut program = Program::<App>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    assert_eq!(
        report.computed_changed,
        ["StatusText", "Headline"],
        "{report:?}"
    );
}

#[test]
fn an_output_that_did_not_change_is_not_listed() {
    let mut program = with_calls(2);
    // the data of a call changes, so values are worked out again; none of their outputs differ
    let report = program.send(&(), Event::Title(CallId(1), "other".into()));
    assert_eq!(report.edited::<Call>(), &[CallId(1)]);
    assert_eq!(report.computed_changed, ["TitleBytes"], "{report:?}");
    let again = program.send(&(), Event::Title(CallId(1), "other".into()));
    assert!(again.computed_changed.is_empty(), "{again:?}");
}

#[test]
fn a_value_that_changed_and_changed_back_in_one_call_is_not_listed() {
    let mut program = with_calls(1);
    let report = program.send_all(
        &(),
        [
            Event::Rename(TurnId(1), "x".into()),
            Event::Rename(TurnId(1), String::new()),
        ],
    );
    assert_eq!(report.edited::<Turn>().len(), 2);
    assert!(report.computed_changed.is_empty(), "{report:?}");
    // a call that opens and is cancelled leaves the count as it was; only the title it holds
    // adds up
    let report = program.send_all(
        &(),
        [
            Event::Request(TurnId(1), CallId(9)),
            Event::Cancel(CallId(9)),
        ],
    );
    assert_eq!(report.added::<Call>(), &[CallId(9)]);
    assert_eq!(report.computed_changed, ["TitleBytes"], "{report:?}");
    assert_eq!(program.value::<OpenCount>(), &1);
}

#[test]
fn a_call_that_changes_nothing_works_nothing_out() {
    let mut program = with_calls(2);
    let before = runs();
    // refused: the call is not asking
    let refused = program.send(&(), Event::Grant(CallId(1)));
    assert_eq!(refused.refused::<Call>().len(), 1, "{refused:?}");
    // nobody there
    let missing = program.send(&(), Event::Finish(CallId(77)));
    assert!(!missing.ignored::<Call>().is_empty(), "{missing:?}");
    assert_eq!(runs(), before);
    let moved = program.send(&(), Event::Finish(CallId(1)));
    assert_eq!(moved.computed_changed, ["OpenCount", "Headline"]);
    assert_eq!(runs(), before + 1);
}

#[test]
fn each_value_is_worked_out_once_in_a_call_however_many_events_it_holds() {
    let mut program = with_calls(3);
    let before = runs();
    let report = program.send_all(
        &(),
        [
            Event::Finish(CallId(1)),
            Event::Finish(CallId(2)),
            Event::Cancel(CallId(3)),
        ],
    );
    assert_eq!(runs(), before + 1, "{report:?}");
    assert_eq!(program.value::<OpenCount>(), &0);
    assert_eq!(report.computed_changed, ["OpenCount", "Headline", "Idle"]);
}

#[test]
fn a_cloned_program_has_the_same_values_and_runs_alone() {
    let mut program = with_calls(2);
    let mut copy = program.clone();
    assert_eq!(copy.value::<OpenCount>(), program.value::<OpenCount>());
    assert_eq!(copy.value::<Headline>(), program.value::<Headline>());
    let _ = copy.send(&(), Event::Finish(CallId(1)));
    assert_eq!(copy.value::<OpenCount>(), &1);
    assert_eq!(program.value::<OpenCount>(), &2);
    let _ = program.send(&(), Event::Cancel(CallId(2)));
    assert_eq!(program.value::<OpenCount>(), &1);
    assert_eq!(copy.value::<Headline>(), "turn \"\" is open, 1 open");
}

#[test]
fn a_stop_refreshes_values_to_match_the_machines_as_left() {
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
        let open = program
            .app()
            .calls
            .iter()
            .filter(|(_, call)| call.is_open())
            .count();
        assert_eq!(
            program.value::<OpenCount>(),
            &open,
            "steps {steps}: {report:?}"
        );
        assert_eq!(
            report.computed_changed.contains(&"OpenCount"),
            open > 0,
            "steps {steps}: {report:?}"
        );
    }
    assert!(stopped_somewhere);
}

#[test]
fn the_picture_of_an_app_with_values_says_what_they_read() {
    let text = Program::<App>::picture().text();
    assert!(text.contains("worked out in this order"), "{text}");
    assert!(text.contains("what `compute` works out"), "{text}");
    assert_file_current("tests/wiring_values.txt", &text);
}
