//! The guard on `unchanged` rows: the effects test runs the reactions on a "move" that
//! changed nothing and fails if they would produce something.

use state_graph::{machine, NoGiven};
use state_graph_diagram::{EffectsFile, Samples};

#[derive(Clone, Debug, PartialEq)]
pub struct Items(pub usize);

#[derive(Clone, Debug, PartialEq)]
pub struct ItemsFlushed;

mod tray {
    use super::*;

    machine! {
        name: Tray;
        refusals: "t.tray";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy }
        inputs { Flush, Fill }
        shared: Items;
        reactions { flush_items -> ItemsFlushed; }

        start: Idle;
        final: [];

        transitions {
            Idle + Flush => unchanged("nothing to flush");
            Idle + Fill => Busy no_effects("filling is silent");
            Busy + Flush => Idle;
            Busy + Fill => refused(busy);
        }
    }

    fn flush_items(c: &Change<'_>) -> Vec<ItemsFlushed> {
        let open = c.new_shared.0;
        if matches!(c.event, Input::Flush(_)) && open > 0 {
            vec![ItemsFlushed]
        } else {
            vec![]
        }
    }

    fn inputs(samples: Samples<Tray>) -> Samples<Tray> {
        samples.input("flush", Input::Flush(Flush), NoGiven).input(
            "fill",
            Input::Fill(Fill),
            NoGiven,
        )
    }

    /// The trap: an idle tray with two open items, where "nothing to flush" is wrong.
    #[test]
    #[should_panic(
        expected = "row `Idle + Flush` is marked unchanged(\"nothing to flush\"), but reaction `flush_items` returns ItemsFlushed for sample state `idle_two`: this row moves in that case, so name its state instead"
    )]
    fn an_unchanged_row_a_reaction_would_react_to_fails() {
        let samples = inputs(
            Samples::new()
                .state("idle_two", State::Idle(Idle), Items(2))
                .state("busy_two", State::Busy(Busy), Items(2)),
        );
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }

    #[test]
    fn a_correct_unchanged_row_passes() {
        let samples = inputs(
            Samples::new()
                .state("idle_zero", State::Idle(Idle), Items(0))
                .state("busy_two", State::Busy(Busy), Items(2)),
        );
        EffectsFile::new(samples).assert_current("tests/tray.effects.txt");
    }

    #[test]
    #[should_panic(
        expected = "row `Idle + Flush` is unchanged(\"..\") but no sample reached it, so the guard did not check it: add a sample or delete the row"
    )]
    fn an_unchanged_row_no_sample_reaches_fails() {
        let samples = inputs(Samples::new().state("busy_two", State::Busy(Busy), Items(2)));
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }
}

mod pane {
    use super::*;

    machine! {
        name: Pane;
        refusals: "t.pane";
        derive: Debug, Clone, PartialEq;

        states { Showing, Gone }
        inputs { Refresh, Close }
        shared: Items;
        reactions { render -> ItemsFlushed; }

        start: Showing;
        final: [Gone];

        transitions {
            Showing + Refresh => Showing | unchanged by update;
            Showing + Close => Gone;
            Gone + Refresh => refused(gone);
            Gone + Close => refused(gone);
        }
    }

    /// Unchanged when there is nothing open.
    fn update(
        _s: &Showing,
        _i: &Refresh,
        items: &mut Items,
    ) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
        if items.0 == 0 {
            Ok(ShowingRefresh::Unchanged)
        } else {
            Ok(ShowingRefresh::Showing(Showing))
        }
    }

    /// Renders on every move and does not compare old and new.
    fn render(_c: &Change<'_>) -> Vec<ItemsFlushed> {
        vec![ItemsFlushed]
    }

    #[test]
    fn a_row_whose_function_chose_unchanged_is_no_failure_and_the_file_says_so() {
        let samples = Samples::<Pane>::new()
            .state("showing_0", State::Showing(Showing), Items(0))
            .state("showing_2", State::Showing(Showing), Items(2))
            .state("gone", State::Gone(Gone), Items(0))
            .input("refresh", Input::Refresh(Refresh), NoGiven)
            .input("close", Input::Close(Close), NoGiven);
        EffectsFile::new(samples).assert_current("tests/decided_unchanged.effects.txt");
    }
}

/// The same for a group: the function of `[Showing, Hidden] + Refresh` chose, and each
/// row of the group says which effects the reaction would have produced.
mod group {
    use super::*;

    machine! {
        name: Pane;
        refusals: "t.group";
        derive: Debug, Clone, PartialEq;

        states { Showing, Hidden }
        inputs { Refresh, Toggle }
        shared: Items;
        reactions { render -> ItemsFlushed; }

        start: Showing;
        final: [];

        transitions {
            [Showing, Hidden] + Refresh => same | unchanged by refresh;
            Showing + Toggle => Hidden;
            Hidden + Toggle => Showing;
        }
    }

    fn refresh(_i: &Refresh, items: &mut Items) -> Result<RefreshResult, RefreshRefusal> {
        Ok(if items.0 == 0 {
            RefreshResult::Unchanged
        } else {
            RefreshResult::Same
        })
    }

    /// Renders on every move and does not compare old and new.
    fn render(_c: &Change<'_>) -> Vec<ItemsFlushed> {
        vec![ItemsFlushed]
    }

    #[test]
    fn a_group_whose_function_chose_unchanged_is_no_failure_and_the_file_says_so() {
        let samples = Samples::<Pane>::new()
            .state("showing_0", State::Showing(Showing), Items(0))
            .state("showing_2", State::Showing(Showing), Items(2))
            .state("hidden_0", State::Hidden(Hidden), Items(0))
            .state("hidden_2", State::Hidden(Hidden), Items(2))
            .input("refresh", Input::Refresh(Refresh), NoGiven)
            .input("toggle", Input::Toggle(Toggle), NoGiven);
        EffectsFile::new(samples).assert_current("tests/group_decided_unchanged.effects.txt");
    }
}

/// The documented limit: a reaction that compares old and new returns nothing on
/// `new = old`, so the guard cannot see a wrong `unchanged` answer. The unchanged
/// samples list in the file is what shows it: `showing_2` is listed although it should
/// have moved.
mod limit {
    use super::*;

    machine! {
        name: Pane;
        refusals: "t.limit";
        derive: Debug, Clone, PartialEq;

        states { Showing, Gone }
        inputs { Refresh, Close }
        shared: Items;
        reactions { render -> ItemsFlushed; }

        start: Showing;
        final: [Gone];

        transitions {
            Showing + Refresh => Showing | unchanged by update;
            Showing + Close => Gone no_effects("closing is silent");
            Gone + Refresh => refused(gone);
            Gone + Close => unchanged("already closed");
        }
    }

    /// Wrong for two open items: answers unchanged there, though it should refresh.
    fn update(
        _s: &Showing,
        _i: &Refresh,
        items: &mut Items,
    ) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
        if items.0 == 2 {
            return Ok(ShowingRefresh::Unchanged);
        }
        items.0 += 1;
        Ok(ShowingRefresh::Showing(Showing))
    }

    /// Compares the shared data before and after, so on `new = old` it returns nothing.
    fn render(c: &Change<'_>) -> Vec<ItemsFlushed> {
        if c.old_shared == c.new_shared {
            vec![]
        } else {
            vec![ItemsFlushed]
        }
    }

    #[test]
    fn the_guard_misses_it_and_the_file_shows_it() {
        let samples = Samples::<Pane>::new()
            .state("showing_1", State::Showing(Showing), Items(1))
            .state("showing_2", State::Showing(Showing), Items(2))
            .state("gone", State::Gone(Gone), Items(0))
            .input("refresh", Input::Refresh(Refresh), NoGiven)
            .input("close", Input::Close(Close), NoGiven);
        EffectsFile::new(samples).assert_current("tests/pane_limit.effects.txt");
    }
}
