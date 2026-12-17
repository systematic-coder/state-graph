//! Random events against the real domain, with the app checked from scratch after each one.
//! This is the test that finds what nobody thought of: the audit does not share the sweep's
//! marking or waking, so a machine the sweep missed, ended too early, or ended in the wrong
//! order shows up as a machine whose needs do not hold.

use crate::support::*;
use state_graph_wiring::*;

/// A small seeded generator, so a failing seed can be run again.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, most: u64) -> u32 {
        (self.next() % most) as u32
    }
}

fn running_or_asking(random: &mut Xorshift) -> call::State {
    if random.below(2) == 0 {
        call::State::Running(call::Running)
    } else {
        call::State::Asking(call::Asking)
    }
}

fn some_event(random: &mut Xorshift, depth: u32) -> Event {
    let turn = TurnId(1 + random.below(2));
    let call = CallId(1 + random.below(4));
    match random.below(if depth == 0 { 20 } else { 19 }) {
        0 | 1 => Event::Begin(turn),
        2..=4 => Event::Request(turn, call),
        5 | 6 => Event::Ask(call),
        7 => Event::Answer(call, random.below(2) == 0),
        8 => Event::Cancel(call),
        9 => Event::Finish(call),
        10 => Event::Grant(call),
        11 => Event::End(turn),
        12 => Event::CloseTurn(turn),
        13 => Event::Rename(turn, "named".into()),
        17 => Event::Watch(WatchId(1 + random.below(2))),
        18 => Event::Cancel(call),
        14 => Event::Restore(turn, turn::State::Ending(turn::Ending)),
        15 => Event::RestoreCall(call, running_or_asking(random)),
        16 => Event::RestoreCall(call, running_or_asking(random)),
        _ => {
            let count = 1 + random.below(3);
            Event::Batch((0..count).map(|_| some_event(random, depth + 1)).collect())
        }
    }
}

/// Every machine's three stamps, to see that none ever goes back for the same start.
type Stamps = Vec<(
    &'static str,
    u32,
    state_graph_wiring::__private::Stamp,
    state_graph_wiring::__private::Stamp,
    state_graph_wiring::__private::Stamp,
)>;

fn stamps(program: &Program<App>) -> Stamps {
    let app = program.app();
    let mut all = Vec::new();
    for (id, _) in app.turns.iter() {
        if let (Some(s), Some(m), Some(d)) = (
            app.turns.spawn_stamp(id),
            app.turns.machine_stamp(id),
            app.turns.data_stamp(id),
        ) {
            all.push(("Turn", id.0, s, m, d));
        }
    }
    for (id, _) in app.calls.iter() {
        if let (Some(s), Some(m), Some(d)) = (
            app.calls.spawn_stamp(id),
            app.calls.machine_stamp(id),
            app.calls.data_stamp(id),
        ) {
            all.push(("Call", id.0, s, m, d));
        }
    }
    for (id, _) in app.approvals.iter() {
        if let (Some(s), Some(m), Some(d)) = (
            app.approvals.spawn_stamp(id),
            app.approvals.machine_stamp(id),
            app.approvals.data_stamp(id),
        ) {
            all.push(("Approval", id.0, s, m, d));
        }
    }
    all
}

/// What must end before what: a call's approval and lease before the call, and every call
/// before the turn. (`Every` readers end a sweep later, so they are left out.)
fn removal_order_holds(out: &[Output]) -> Result<(), String> {
    let left: Vec<(&str, u32)> = out
        .iter()
        .filter_map(|out| match out {
            Output::Left(name, id) => Some((*name, *id)),
            _ => None,
        })
        .collect();
    for (at, (name, id)) in left.iter().enumerate() {
        for (later_name, later_id) in &left[at + 1..] {
            let wrong = match *name {
                "Turn" => *later_name == "Call",
                "Call" => matches!(*later_name, "Approval" | "Lease") && later_id == id,
                _ => false,
            };
            if wrong {
                return Err(format!("{later_name} {later_id} ended after {name} {id}"));
            }
        }
    }
    Ok(())
}

fn run_seed(seed: u64) -> Result<(), String> {
    let mut random = Xorshift(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut program = Program::<App>::new();
    let mut before = stamps(&program);
    for step in 0..300 {
        let event = some_event(&mut random, 0);
        let report = program.send(event.clone());
        if let Some(why) = &report.stopped {
            return Err(format!("step {step} {event:?}: stopped: {why}"));
        }
        if let Err(why) = program.audit() {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        if !report.broken::<Approval>().is_empty() || !report.broken::<Call>().is_empty() {
            return Err(format!(
                "step {step} {event:?}: a send found nothing: {report:?}"
            ));
        }
        if let Err(why) = removal_order_holds(&report.out) {
            return Err(format!("step {step} {event:?}: {why}: {:?}", report.out));
        }
        let after = stamps(&program);
        for (name, id, spawned, machine, data) in &before {
            // the same machine (same start) never has a stamp that went back
            if let Some((_, _, _, m, d)) = after
                .iter()
                .find(|(n, i, s, _, _)| n == name && i == id && s == spawned)
            {
                if m < machine || d < data {
                    return Err(format!("step {step}: a stamp of {name} {id} went back"));
                }
            }
        }
        before = after;
    }
    Ok(())
}

#[test]
fn random_events_never_leave_a_machine_alive_without_what_it_needs() {
    let failing: Vec<String> = (1..=40)
        .filter_map(|seed| {
            run_seed(seed)
                .err()
                .map(|why| format!("seed {seed}: {why}"))
        })
        .collect();
    assert!(failing.is_empty(), "failing seeds:\n{}", failing.join("\n"));
}
