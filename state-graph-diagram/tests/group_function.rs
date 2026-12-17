//! A group with a function gives the same diagram and the same effects file as the table
//! written row by row. The one difference is each row's function name, which the diagram
//! prints, so the comparison leaves those lines out.

#![allow(clippy::expect_used)]

use state_graph::{machine, Machine};
use state_graph_diagram::{to_diag_json, EffectsFile, Samples};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Told;

mod grouped {
    use super::*;

    machine! {
        name: Desk;
        refusals: "t.desk";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy { n: u32 } }
        inputs { Pick, Ask }
        shared: Count;
        reactions { told -> Told; }

        start: Idle;
        final: [];

        transitions {
            [Idle, Busy] + Pick => Idle | Busy | refused(none_yet) by pick;
            [Idle, Busy] + Ask => same | unchanged by ask no_effects("asking changes nothing that is reported");
        }
    }

    fn pick(_i: &Pick, count: &mut Count) -> Result<PickResult, PickRefusal> {
        match count.n {
            0 => Err(PickRefusal::NoneYet),
            1 => Ok(PickResult::Idle(Idle)),
            n => Ok(PickResult::Busy(Busy { n })),
        }
    }

    fn ask(_i: &Ask, count: &mut Count) -> Result<AskResult, AskRefusal> {
        Ok(if count.n.is_multiple_of(2) {
            AskResult::Same
        } else {
            AskResult::Unchanged
        })
    }

    fn told(c: &Change<'_>) -> Vec<Told> {
        if c.old == c.new {
            vec![]
        } else {
            vec![Told]
        }
    }

    pub fn samples() -> Samples<Desk> {
        samples_of(State::Idle(Idle), State::Busy(Busy { n: 5 }))
    }

    fn samples_of(idle: State, busy: State) -> Samples<Desk> {
        let mut samples = Samples::new();
        for n in 0..4 {
            samples = samples
                .state(&format!("idle_{n}"), idle.clone(), Count { n })
                .state(&format!("busy_{n}"), busy.clone(), Count { n });
        }
        samples
            .input("pick", Input::Pick(Pick), state_graph::NoGiven)
            .input("ask", Input::Ask(Ask), state_graph::NoGiven)
    }
}

mod by_row {
    use super::*;

    machine! {
        name: Desk;
        refusals: "t.desk";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy { n: u32 } }
        inputs { Pick, Ask }
        shared: Count;
        reactions { told -> Told; }

        start: Idle;
        final: [];

        transitions {
            Idle + Pick => Idle | Busy | refused(none_yet) by pick_idle;
            Busy + Pick => Idle | Busy | refused(none_yet) by pick_busy;
            Idle + Ask => same | unchanged by ask_idle no_effects("asking changes nothing that is reported");
            Busy + Ask => same | unchanged by ask_busy no_effects("asking changes nothing that is reported");
        }
    }

    fn decide(count: &Count) -> Result<Option<u32>, ()> {
        match count.n {
            0 => Err(()),
            1 => Ok(None),
            n => Ok(Some(n)),
        }
    }

    fn pick_idle(_s: &Idle, _i: &Pick, count: &mut Count) -> Result<IdlePick, IdlePickRefusal> {
        match decide(count) {
            Err(()) => Err(IdlePickRefusal::NoneYet),
            Ok(None) => Ok(IdlePick::Idle(Idle)),
            Ok(Some(n)) => Ok(IdlePick::Busy(Busy { n })),
        }
    }

    fn pick_busy(_s: &Busy, _i: &Pick, count: &mut Count) -> Result<BusyPick, BusyPickRefusal> {
        match decide(count) {
            Err(()) => Err(BusyPickRefusal::NoneYet),
            Ok(None) => Ok(BusyPick::Idle(Idle)),
            Ok(Some(n)) => Ok(BusyPick::Busy(Busy { n })),
        }
    }

    fn ask_idle(_i: &Ask, count: &mut Count) -> Result<AskIdleResult, AskIdleRefusal> {
        Ok(if count.n.is_multiple_of(2) {
            AskIdleResult::Same
        } else {
            AskIdleResult::Unchanged
        })
    }

    fn ask_busy(_i: &Ask, count: &mut Count) -> Result<AskBusyResult, AskBusyRefusal> {
        Ok(if count.n.is_multiple_of(2) {
            AskBusyResult::Same
        } else {
            AskBusyResult::Unchanged
        })
    }

    fn told(c: &Change<'_>) -> Vec<Told> {
        if c.old == c.new {
            vec![]
        } else {
            vec![Told]
        }
    }

    pub fn samples() -> Samples<Desk> {
        let mut samples = Samples::new();
        for n in 0..4 {
            samples = samples
                .state(&format!("idle_{n}"), State::Idle(Idle), Count { n })
                .state(
                    &format!("busy_{n}"),
                    State::Busy(Busy { n: 5 }),
                    Count { n },
                );
        }
        samples
            .input("pick", Input::Pick(Pick), state_graph::NoGiven)
            .input("ask", Input::Ask(Ask), state_graph::NoGiven)
    }
}

fn without_function_names(json: String) -> String {
    json.lines()
        .filter(|line| !line.contains("\"function\":"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_diagram_equals_the_table_written_row_by_row() {
    let grouped = without_function_names(to_diag_json(grouped::Desk::GRAPH));
    let by_row = without_function_names(to_diag_json(by_row::Desk::GRAPH));
    assert_eq!(grouped, by_row);
    assert!(grouped.contains("Busy__Ask__unchanged"), "{grouped}");
}

#[test]
fn the_effects_file_equals_the_table_written_row_by_row() {
    EffectsFile::new(grouped::samples()).assert_current("tests/group_function.effects.txt");
    EffectsFile::new(by_row::samples()).assert_current("tests/group_function.effects.txt");
}
