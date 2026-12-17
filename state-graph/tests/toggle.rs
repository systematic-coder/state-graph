//! The spec's Toggle machine, end to end through the generated code.

use coded_error::{CodedError, ErrorClass};
use state_graph::{machine, Machine, Step};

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
fn off_tap_starts_turning_on() {
    assert_eq!(
        Toggle::transition(&State::Off(Off), &Input::Tap(Tap)),
        Step::Moved(State::TurningOn(TurningOn))
    );
}

#[test]
fn turning_on_refuses_a_second_tap_and_keeps_the_state() {
    assert_eq!(
        Toggle::transition(&State::TurningOn(TurningOn), &Input::Tap(Tap)),
        Step::Refused(Refusal::Busy)
    );
}

#[test]
fn turning_on_failure_returns_to_off() {
    assert_eq!(
        Toggle::transition(&State::TurningOn(TurningOn), &Input::Failed(Failed)),
        Step::Moved(State::Off(Off))
    );
}

#[test]
fn refusal_has_its_code_and_class() {
    assert_eq!(Refusal::Busy.code(), "app.toggle.busy");
    assert_eq!(Refusal::Busy.class(), ErrorClass::Logical);
    assert_eq!(Refusal::NotSaving.code(), "app.toggle.not_saving");
}

#[test]
fn graph_is_the_table() {
    assert_eq!(Toggle::GRAPH.rows.len(), 12);
    assert_eq!(Toggle::GRAPH.start, "Off");
    assert_eq!(Toggle::GRAPH.name, "Toggle");
    assert_eq!(Toggle::GRAPH.shared, None);
    assert!(Toggle::GRAPH.shared_except.is_empty());
    assert_eq!(Toggle::GRAPH.refusal_namespace, "app.toggle");
}

#[test]
fn state_and_input_report_their_names() {
    assert_eq!(State::TurningOn(TurningOn).name(), "TurningOn");
    assert_eq!(Input::Saved(Saved).name(), "Saved");
}
