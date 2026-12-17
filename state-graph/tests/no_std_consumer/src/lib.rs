//! A `#![no_std]` library that uses `machine!` with `alloc` and nothing from `std`.
//! It has a refusal and a reaction, the two places the macro builds a `Vec`.
#![no_std]

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;
use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Dimmed;

machine! {
    name: Lamp;
    refusals: "app.lamp";

    states { Off, On { level: u8 } }
    inputs { Switch, Dim { by: u8 } }
    reactions { announce_dim -> Dimmed; }

    start: Off;
    final: [];

    transitions {
        Off + Switch => On by turn_on;
        Off + Dim    => refused(dark);
        On  + Switch => Off;
        On  + Dim    => On by dim;
    }
}

fn turn_on(_s: &Off, _i: &Switch) -> Result<OffSwitch, OffSwitchRefusal> {
    Ok(OffSwitch::On(On { level: 1 }))
}

fn dim(s: &On, i: &Dim) -> Result<OnDim, OnDimRefusal> {
    Ok(OnDim::On(On {
        level: s.level.saturating_sub(i.by),
    }))
}

fn announce_dim(change: &Change<'_>) -> Vec<Dimmed> {
    if matches!(change.event, Input::Dim(_)) {
        vec![Dimmed]
    } else {
        vec![]
    }
}
