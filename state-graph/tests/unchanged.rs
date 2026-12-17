//! `unchanged`: a row that says so never changes anything (`unchanged("why")`), and a row
//! function may answer it at run time (`| unchanged by f`).

#![allow(clippy::expect_used)]

use state_graph::{machine, Applied, Machine, Row, RowUnchanged, Running, Step};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Counter {
    pub refreshes: u32,
}

machine! {
    name: Page;
    refusals: "app.page";
    derive: Debug, Clone, PartialEq;

    states { Showing, Gone }
    inputs { Refresh, Close }
    shared: Counter;

    start: Showing;
    final: [Gone];

    transitions {
        Showing + Refresh => Showing | unchanged by update;
        Showing + Close   => Gone;
        Gone    + Refresh => refused(gone) | unchanged by late;
        Gone    + Close   => unchanged("already closed");
    }
}

// Counts the refresh, then answers: with a move on an even count, unchanged on an odd one.
fn update(
    _s: &Showing,
    _i: &Refresh,
    counter: &mut Counter,
) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
    counter.refreshes += 1;
    if counter.refreshes.is_multiple_of(2) {
        Ok(ShowingRefresh::Showing(Showing))
    } else {
        Ok(ShowingRefresh::Unchanged)
    }
}

fn late(
    _s: &Gone,
    _i: &Refresh,
    _counter: &mut Counter,
) -> Result<GoneRefresh, GoneRefreshRefusal> {
    Ok(GoneRefresh::Unchanged)
}

fn row<'a>(state: &str, input: &str) -> &'a Row {
    Page::GRAPH
        .rows
        .iter()
        .find(|row| row.state == state && row.input == input)
        .expect("row exists")
}

#[test]
fn unchanged_row_changes_nothing() {
    let mut run = Running::<Page>::new(State::Gone(Gone), Counter { refreshes: 7 });
    assert!(matches!(
        run.apply(&Input::Close(Close)),
        Applied::Unchanged
    ));
    assert_eq!(run.state(), &State::Gone(Gone));
    assert_eq!(run.shared(), &Counter { refreshes: 7 });
    assert_eq!(
        Page::transition_with(
            &State::Gone(Gone),
            &mut Counter::default(),
            &Input::Close(Close),
            &state_graph::NoGiven
        ),
        Step::Unchanged
    );
    assert_eq!(
        row("Gone", "Close").unchanged,
        RowUnchanged::Always("already closed")
    );
}

#[test]
fn function_answers_unchanged_and_drops_shared_changes() {
    assert_eq!(row("Showing", "Refresh").unchanged, RowUnchanged::Decided);
    let mut run = Running::<Page>::new(State::Showing(Showing), Counter::default());
    // The function counts first, then answers unchanged: the count is lost with the copy.
    assert!(matches!(
        run.apply(&Input::Refresh(Refresh)),
        Applied::Unchanged
    ));
    assert_eq!(run.state(), &State::Showing(Showing));
    assert_eq!(run.shared(), &Counter { refreshes: 0 });
}

#[test]
fn a_function_row_that_answers_a_move_still_moves() {
    let mut run = Running::<Page>::new(State::Showing(Showing), Counter { refreshes: 1 });
    assert!(matches!(
        run.apply(&Input::Refresh(Refresh)),
        Applied::Moved { .. }
    ));
    assert_eq!(run.state(), &State::Showing(Showing));
    assert_eq!(run.shared(), &Counter { refreshes: 2 });
}

#[test]
fn refused_or_unchanged_row_on_a_final_state() {
    let mut run = Running::<Page>::new(State::Gone(Gone), Counter::default());
    assert!(matches!(
        run.apply(&Input::Refresh(Refresh)),
        Applied::Unchanged
    ));
    assert_eq!(row("Gone", "Refresh").unchanged, RowUnchanged::Decided);
    assert_eq!(row("Gone", "Refresh").refusals, &["gone"]);
    assert!(row("Gone", "Refresh").targets.is_empty());
}

mod grouped {
    use super::*;

    machine! {
        name: Pair;
        refusals: "app.pair";
        derive: Debug, Clone, PartialEq;

        states { A, B, C }
        inputs { Poke, Go }

        start: A;
        final: [C];

        transitions {
            [A, B, C] + Poke => unchanged("nothing to poke");
            A + Go => B;
            B + Go => C;
            C + Go => refused(done);
        }
    }

    #[test]
    fn a_group_can_say_unchanged_and_each_pair_gets_the_reason() {
        let pokes: Vec<_> = Pair::GRAPH
            .rows
            .iter()
            .filter(|row| row.input == "Poke")
            .collect();
        assert_eq!(pokes.len(), 3);
        assert!(pokes
            .iter()
            .all(|row| row.unchanged == RowUnchanged::Always("nothing to poke")));
        assert_eq!(
            Pair::transition(&State::C(C), &Input::Poke(Poke)),
            Step::Unchanged
        );
    }
}
