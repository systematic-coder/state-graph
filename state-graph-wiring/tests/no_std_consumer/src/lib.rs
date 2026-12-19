//! A `#![no_std]` library with a machine that has shared data, both derives, `Wired` and `Door`,
//! and a program that starts, restores and reads.
#![no_std]
extern crate alloc;

use alloc::string::String;
use state_graph::NoEffect;
use state_graph_wiring::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Books {
    pub entries: u32,
}

pub mod ledger {
    use super::*;

    state_graph::machine! {
        name: Ledger;
        refusals: "app.ledger";
        derive: Debug, Clone, PartialEq;

        states { Open, Closed }
        inputs { Close }
        shared: Books except [Closed];

        start: Open;
        final: [Closed];

        transitions {
            Open + Close => Closed;
            Closed + Close => unchanged("already closed");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LedgerId(pub u32);

#[derive(HoldsMachine)]
#[machine(id = LedgerId)]
pub struct Ledger {
    machine: Locked<ledger::Ledger>,
    pub title: String,
}

#[derive(Default, Wiring)]
pub struct App {
    pub ledgers: Machines<Ledger>,
}

impl Wired<App> for Ledger {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _id: &LedgerId, _out: &mut Outbox<App, Self>, effect: NoEffect) {
        match effect {}
    }
}

impl Door for App {
    type Facts = ();
    type Event = (LedgerId, String);
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, (id, title): (LedgerId, String)) {
        out.spawn::<Ledger>(
            id,
            ledger::State::Open(ledger::Open),
            Books::default(),
            move |machine| Ledger { machine, title },
        );
    }
}

/// Starts one ledger, restores another, and counts what the program holds.
pub fn go() -> usize {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), (LedgerId(1), String::from("first")));
    let (restored, _) = Program::<App>::restored(&(), |out| {
        out.restore::<Ledger>(
            LedgerId(2),
            Ledger {
                machine: Locked::at(ledger::State::Open(ledger::Open), Books { entries: 4 }),
                title: String::from("saved"),
            },
        );
    });
    program.app().ledgers.len() + restored.app().ledgers.len()
}
