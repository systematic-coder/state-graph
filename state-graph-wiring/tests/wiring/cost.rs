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
    let (program, _) = Program::<App>::restored(&(), |out| {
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
    let report = program.send(&(), Event::Finish(CallId(500)));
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
        let report = program.send(&(), Event::Title(CallId(7), text.clone()));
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
        let report = program.send(&(), Event::Grant(CallId(3)));
        assert!(report.computed_changed.is_empty());
    }
    assert_eq!(open_count_runs() - open, 0);
    assert_eq!(title_bytes_runs() - bytes, 0);
}

fn view_runs() -> usize {
    CALL_VIEW_RUNS.with(Cell::get)
}

#[test]
fn an_edit_among_a_thousand_calls_works_each_row_out_once_and_lists_one() {
    let mut program = a_thousand_calls();
    assert_eq!(program.values_of::<CallView>().count(), 1_000);
    let before = view_runs();
    let report = program.send(&(), Event::Title(CallId(500), "new".into()));
    assert_eq!(view_runs() - before, 1_000);
    assert_eq!(report.each_changed::<CallView>(), [CallId(500)]);
}

#[test]
fn a_thousand_streamed_pieces_work_a_thousand_rows_out_each_and_list_one() {
    let mut program = a_thousand_calls();
    let before = view_runs();
    let mut text = String::new();
    for piece in 0..1_000 {
        text.push('x');
        let report = program.send(&(), Event::Title(CallId(7), text.clone()));
        assert_eq!(
            report.each_changed::<CallView>(),
            [CallId(7)],
            "piece {piece}"
        );
    }
    assert_eq!(view_runs() - before, 1_000 * 1_000);
    let row = program.value_of::<CallView>(&CallId(7));
    assert_eq!(row.map(|row| row.title.len()), Some(1_000));
}

#[test]
fn a_call_that_changes_no_machine_works_no_row_out() {
    let mut program = a_thousand_calls();
    let before = view_runs();
    for _ in 0..1_000 {
        let report = program.send(&(), Event::Grant(CallId(3)));
        assert!(report.each_changed::<CallView>().is_empty());
    }
    assert_eq!(view_runs() - before, 0);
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
        let _ = program.send(&(), Event::Title(CallId(7), text.clone()));
    }
    let both = started.elapsed();
    println!("10,000 events, all values and rows of the app worked out: {both:?}");
    // the same events at a call that is not there change nothing, so no value is worked out
    let started = std::time::Instant::now();
    for _ in 0..10_000 {
        let _ = program.send(&(), Event::Title(CallId(99_999), text.clone()));
    }
    let none = started.elapsed();
    println!("10,000 events that change nothing, no value worked out: {none:?}");
}

/// Time per event of the rows of a list of a thousand calls, with short titles and with titles
/// of two thousand characters: `cargo test --release -- --ignored --nocapture
/// time_per_event_with_rows`.
#[test]
#[ignore = "a timing, read by hand"]
fn time_per_event_with_rows() {
    for (length, label) in [
        (8, "titles of 8 characters"),
        (2_000, "titles of 2,000 characters"),
    ] {
        let mut program = a_thousand_calls();
        for id in 1..=1_000 {
            let _ = program.send(&(), Event::Title(CallId(id), "y".repeat(length)));
        }
        let (one, other) = ("a".repeat(length), "b".repeat(length));
        let started = std::time::Instant::now();
        for at in 0..2_000 {
            let title = if at % 2 == 0 { &one } else { &other };
            let _ = program.send(&(), Event::Title(CallId(7), title.clone()));
        }
        let changes = started.elapsed();
        let started = std::time::Instant::now();
        for _ in 0..2_000 {
            let _ = program.send(&(), Event::Title(CallId(99_999), one.clone()));
        }
        let nothing = started.elapsed();
        println!(
            "{label}: {:?} per event that edits a title, {:?} per event that changes nothing",
            changes / 2_000,
            nothing / 2_000
        );
    }
}

/// Time of a hundred edits of one title, sent one at a time and sent in one `send_all`, with a
/// thousand calls and titles of 8 characters: `cargo test --release -- --ignored --nocapture
/// time_of_a_hundred_edits`.
#[test]
#[ignore = "a timing, read by hand"]
fn time_of_a_hundred_edits() {
    let edits = |from: usize| -> Vec<Event> {
        (from..from + 100)
            .map(|at| Event::Title(CallId(7), format!("title {:03}", at % 1_000)))
            .collect()
    };
    for round in 0..3 {
        let mut program = a_thousand_calls();
        let started = std::time::Instant::now();
        for event in edits(round * 100) {
            let _ = program.send(&(), event);
        }
        let one_by_one = started.elapsed();
        let mut program = a_thousand_calls();
        let started = std::time::Instant::now();
        let _ = program.send_all(&(), edits(round * 100));
        let together = started.elapsed();
        println!(
            "100 edits, 1,000 rows: {one_by_one:?} one at a time, {together:?} in one send_all"
        );
    }
}
