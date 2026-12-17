//! The guard on `unchanged` rows with given facts: the trap is a reaction that closes open
//! items on a replay end, where the row says "no replay is open" but items are open.

use state_graph::{machine, NoShared};
use state_graph_diagram::{EffectsFile, Samples};

#[derive(Clone, Debug, PartialEq)]
pub struct CloseItems;

macro_rules! run_machine {
    ($module:ident, $namespace:literal, $reaction:item) => {
        mod $module {
            use super::*;

            machine! {
                name: Run;
                refusals: $namespace;
                derive: Debug, Clone, PartialEq;

                states { Outside, Real }
                inputs { TurnOpened, ReplayEnded }
                given { open_items: usize }
                reactions { close_items -> CloseItems; }

                start: Outside;
                final: [];

                transitions {
                    Outside + TurnOpened => Real no_effects("opening a turn closes nothing");
                    Real + TurnOpened => refused(already_open);
                    Real + ReplayEnded => Outside;
                    Outside + ReplayEnded => unchanged("no replay is open");
                }
            }

            $reaction

            pub fn samples(open_items: usize) -> Samples<Run> {
                Samples::new()
                    .state("outside", State::Outside(Outside), NoShared)
                    .state("real", State::Real(Real), NoShared)
                    .input("turn_opened", Input::TurnOpened(TurnOpened), Given { open_items })
                    .input("replay_ended", Input::ReplayEnded(ReplayEnded), Given { open_items })
            }
        }
    };
}

// Closes items whenever a replay ends and items are open, whatever the old state was.
run_machine!(
    trap,
    "t.trap",
    fn close_items(c: &Change<'_>) -> Vec<CloseItems> {
        if matches!(c.event, Input::ReplayEnded(_)) && c.given.open_items > 0 {
            vec![CloseItems]
        } else {
            vec![]
        }
    }
);

// Closes items only when a real turn ends.
run_machine!(
    correct,
    "t.correct",
    fn close_items(c: &Change<'_>) -> Vec<CloseItems> {
        let ended = matches!(c.event, Input::ReplayEnded(_)) && matches!(c.old, State::Real(_));
        if ended && c.given.open_items > 0 {
            vec![CloseItems]
        } else {
            vec![]
        }
    }
);

#[test]
#[should_panic(
    expected = "row `Outside + ReplayEnded` is marked unchanged(\"no replay is open\"), but reaction `close_items` returns CloseItems for sample state `outside`: this row moves in that case, so name its state instead"
)]
fn an_unchanged_row_with_open_items_fails() {
    EffectsFile::new(trap::samples(2)).assert_current("tests/not_written.effects.txt");
}

#[test]
fn the_same_row_passes_when_the_reaction_looks_at_the_old_state() {
    EffectsFile::new(correct::samples(2)).assert_current("tests/given.effects.txt");
}
