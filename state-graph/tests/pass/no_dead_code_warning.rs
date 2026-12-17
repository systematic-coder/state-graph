// A machine in a private module of a binary, with no derives, must not warn about
// the generated enums' payloads, which only the generated code constructs.
#![deny(dead_code)]

mod light {
    use state_graph::machine;

    machine! {
        name: Light;
        refusals: "app.light";

        states { Off, On { level: u8 } }
        inputs { Switch, Dim { by: u8 } }

        start: Off;
        final: [];

        transitions {
            Off + Switch => On by turn_on;
            Off + Dim    => refused(dark);
            On  + Switch => Off;
            On  + Dim    => refused(no_dimmer);
        }
    }

    fn turn_on(_s: &Off, _i: &Switch) -> Result<OffSwitch, OffSwitchRefusal> {
        Ok(OffSwitch::On(On { level: 1 }))
    }

    pub fn run() -> u8 {
        use state_graph::{Machine, Step};
        match Light::transition(&State::Off(Off), &Input::Switch(Switch)) {
            Step::Moved(State::On(on)) => on.level,
            _ => 0,
        }
    }

    pub fn dim() -> bool {
        use state_graph::{Machine, Step};
        matches!(
            Light::transition(&State::Off(Off), &Input::Dim(Dim { by: 1 })),
            Step::Refused(_)
        )
    }
}

fn main() {
    assert_eq!(light::run(), 1);
    assert!(light::dim());
}
