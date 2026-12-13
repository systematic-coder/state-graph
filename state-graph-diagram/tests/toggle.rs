//! The Toggle machine's diagram must match the committed golden file.

use state_graph::machine;
use state_graph_diagram::assert_diagram_current;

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
fn toggle_diagram_is_current() {
    assert_diagram_current::<Toggle>("tests/toggle.diag.json");
}
