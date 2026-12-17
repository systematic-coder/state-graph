//! What a call costs when the app holds a thousand machines: counts, never timing.
use crate::support::*;
use state_graph_wiring::*;
use std::cell::Cell;

fn open_count_runs() -> usize {
    OPEN_COUNT_RUNS.with(Cell::get)
}

fn title_bytes_runs() -> usize {
    TITLE_BYTES_RUNS.with(Cell::get)
}

fn a_thousand_calls() -> Program<App> {
    let (program, _) = Program::<App>::restored(|out| {
        App::door(
            out,
            Event::Restore(TurnId(1), turn::State::Open(turn::Open)),
        );
        for id in 1..=1_000 {
            App::door(
                out,
                Event::RestoreCall(CallId(id), call::State::Running(call::Running)),
            );
        }
    });
    program
}

#[test]
fn finishing_one_call_among_a_thousand_works_each_value_out_once() {
    let mut program = a_thousand_calls();
    assert_eq!(program.value::<OpenCount>(), &1_000);
    let (open, bytes) = (open_count_runs(), title_bytes_runs());
    let report = program.send(Event::Finish(CallId(500)));
    assert!(report.steps <= 5, "{report:?}");
    assert_eq!(open_count_runs() - open, 1);
    assert_eq!(title_bytes_runs() - bytes, 1);
    assert_eq!(program.value::<OpenCount>(), &999);
}

#[test]
fn ten_thousand_streamed_pieces_work_each_value_out_once_for_each_call() {
    let mut program = a_thousand_calls();
    let (open, bytes) = (open_count_runs(), title_bytes_runs());
    let mut text = String::new();
    for piece in 0..10_000 {
        text.push('x');
        let report = program.send(Event::Title(CallId(7), text.clone()));
        assert_eq!(report.steps, 1, "piece {piece}");
        // the output of the count does not change, and the sum of the titles does
        assert_eq!(report.computed_changed, ["TitleBytes"], "piece {piece}");
    }
    // no value is worked out more than once for a call; this is the whole cost of the choice
    // to read every machine
    assert_eq!(open_count_runs() - open, 10_000);
    assert_eq!(title_bytes_runs() - bytes, 10_000);
    // the other 999 calls are titled "restored"
    assert_eq!(program.value::<TitleBytes>(), &(999 * 8 + 10_000));
}

#[test]
fn a_call_that_changes_no_machine_costs_no_value() {
    let mut program = a_thousand_calls();
    let (open, bytes) = (open_count_runs(), title_bytes_runs());
    for _ in 0..1_000 {
        let report = program.send(Event::Grant(CallId(3)));
        assert!(report.computed_changed.is_empty());
    }
    assert_eq!(open_count_runs() - open, 0);
    assert_eq!(title_bytes_runs() - bytes, 0);
}

/// Time per event with a thousand machines, by hand: `cargo test --release -- --ignored
/// --nocapture time_per_event`.
#[test]
#[ignore = "a timing, read by hand"]
fn time_per_event() {
    let mut program = a_thousand_calls();
    let mut text = String::new();
    let started = std::time::Instant::now();
    for _ in 0..10_000 {
        text.push('x');
        let _ = program.send(Event::Title(CallId(7), text.clone()));
    }
    let both = started.elapsed();
    println!("10,000 events, two values that read every call: {both:?}");
    // the same events at a call that is not there change nothing, so no value is worked out
    let started = std::time::Instant::now();
    for _ in 0..10_000 {
        let _ = program.send(Event::Title(CallId(99_999), text.clone()));
    }
    let none = started.elapsed();
    println!("10,000 events that change nothing, no value worked out: {none:?}");
}
