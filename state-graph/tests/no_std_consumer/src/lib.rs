//! A `#![no_std]` library using every part of `machine!`: shared data with `except`, given, a
//! reaction, group functions (`same` and targets), `unchanged`, `no_effects`, and a second machine with none of them.
#![no_std]
extern crate alloc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use state_graph::{machine, Applied, Running};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Books {
    pub n: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub n: u32,
}

pub mod full {
    use super::*;
    machine! {
        name: Full; refusals: "app.full"; derive: Debug, Clone, PartialEq;
        states { Idle, Busy { who: String }, Closed }
        inputs { Go { who: String }, Bump, Quiet, Shut, Pick }
        shared: Books except [Closed];
        given { limit: u32 }
        reactions { told -> Told; }
        start: Idle; final: [Closed];
        transitions {
            Idle + Go => Busy by start_it;
            [Idle, Busy] + Bump => same | refused(too_many) by bump no_effects("counts only");
            [Idle, Busy] + Quiet => unchanged("quiet");
            Busy + Go => Busy | unchanged by again;
            Idle + Shut => Closed;
            Busy + Shut => Closed by shut;
            [Idle, Busy] + Pick => Idle | Busy | unchanged | refused(too_many) by pick;
            Closed + [Go, Bump, Quiet, Shut, Pick] => refused(closed);
        }
    }
    fn start_it(_s: &Idle, i: &Go, b: &mut Books, _g: &Given) -> Result<IdleGo, IdleGoRefusal> {
        b.n += 1;
        Ok(IdleGo::Busy(Busy { who: i.who.clone() }))
    }
    fn bump(_i: &Bump, b: &mut Books, g: &Given) -> Result<(), BumpRefusal> {
        if b.n >= g.limit {
            Err(BumpRefusal::TooMany)
        } else {
            b.n += 1;
            Ok(())
        }
    }
    fn pick(_i: &Pick, b: &mut Books, g: &Given) -> Result<PickResult, PickRefusal> {
        b.n += 1;
        if b.n > g.limit {
            Err(PickRefusal::TooMany)
        } else if b.n == g.limit {
            Ok(PickResult::Unchanged)
        } else if b.n % 2 == 0 {
            Ok(PickResult::Idle(Idle))
        } else {
            Ok(PickResult::Busy(Busy { who: String::new() }))
        }
    }
    fn again(s: &Busy, i: &Go, _b: &mut Books, _g: &Given) -> Result<BusyGo, BusyGoRefusal> {
        if s.who == i.who {
            Ok(BusyGo::Unchanged)
        } else {
            Ok(BusyGo::Busy(Busy { who: i.who.clone() }))
        }
    }
    fn shut(_s: &Busy, _i: &Shut, _b: &Books, _g: &Given) -> Result<BusyShut, BusyShutRefusal> {
        Ok(BusyShut::Closed(Closed))
    }
    fn told(c: &Change<'_>) -> Vec<Told> {
        if c.old != c.new {
            vec![Told { n: c.given.limit }]
        } else {
            vec![]
        }
    }
    pub fn run() -> usize {
        let mut r = Running::<Full>::new(State::Idle(Idle), Books::default());
        let g = Given { limit: 3 };
        match r.apply_with(&Input::Go(Go { who: "a".into() }), &g) {
            Applied::Moved { effects } => effects.len(),
            _ => 0,
        }
    }
}
// a machine with no refusals, no shared, no reactions, no given
pub mod bare {
    use state_graph::machine;
    machine! { name: Bare; refusals: "app.bare"; states { A, B } inputs { X } start: A; final: [B]; transitions { A + X => B; B + X => unchanged("done"); } }
}
pub fn go() -> usize {
    full::run()
}
