//! A table written with grouped rows equals the same table written row by row,
//! with the rows in the order a group expands to (state-major, as written).

use state_graph::{machine, Machine};

mod grouped {
    use super::*;

    machine! {
        name: Upload;
        refusals: "app.upload";
        derive: Debug, Clone, PartialEq;

        states { Idle, Sending, Done }
        inputs { Pause, Resume, Send }

        start: Idle;
        final: [Done];

        transitions {
            [Idle, Done] + [Pause, Resume] => refused(not_uploading);
            Idle + Send => Sending;
            Sending + Send => Done;
            Sending + [Pause, Resume] => Sending;
            Done + Send => refused(finished);
        }
    }
}

mod single {
    use super::*;

    machine! {
        name: Upload;
        refusals: "app.upload";
        derive: Debug, Clone, PartialEq;

        states { Idle, Sending, Done }
        inputs { Pause, Resume, Send }

        start: Idle;
        final: [Done];

        transitions {
            Idle + Pause => refused(not_uploading);
            Idle + Resume => refused(not_uploading);
            Done + Pause => refused(not_uploading);
            Done + Resume => refused(not_uploading);
            Idle + Send => Sending;
            Sending + Send => Done;
            Sending + Pause => Sending;
            Sending + Resume => Sending;
            Done + Send => refused(finished);
        }
    }
}

#[test]
fn graph_rows_are_one_per_pair_and_equal() {
    assert_eq!(grouped::Upload::GRAPH.rows.len(), 9);
    assert_eq!(grouped::Upload::GRAPH, single::Upload::GRAPH);
}

#[test]
fn transition_gives_the_same_step_for_every_pair() {
    macro_rules! for_each_input {
        ($s:ident) => {
            same_step!($s, Pause);
            same_step!($s, Resume);
            same_step!($s, Send);
        };
    }
    macro_rules! same_step {
        ($s:ident, $i:ident) => {
            assert_eq!(
                format!(
                    "{:?}",
                    grouped::Upload::transition(
                        &grouped::State::$s(grouped::$s),
                        &grouped::Input::$i(grouped::$i)
                    )
                ),
                format!(
                    "{:?}",
                    single::Upload::transition(
                        &single::State::$s(single::$s),
                        &single::Input::$i(single::$i)
                    )
                ),
            )
        };
    }
    for_each_input!(Idle);
    for_each_input!(Sending);
    for_each_input!(Done);
}
