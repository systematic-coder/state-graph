//! Random events against the real domain, with the app checked from scratch after each one.
//! This is the test that finds what nobody thought of. It keeps its own model of who lives,
//! written here and sharing nothing with the crate's readers, marking or waking: before every
//! sweep it takes a copy of the app and works out who lives by taking away, again and again,
//! whatever the rules of the domain say should not stay; after the sweep the app must hold
//! exactly those machines. A machine the sweep missed, ended too early, or ended in the wrong
//! order shows up at once, and so does anything that runs after a limit stopped the round.

use crate::support::*;
use state_graph_wiring::__private::Moment;
use state_graph_wiring::*;
use std::collections::BTreeSet;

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

/// The ids of the machines of the domain that decide who lives, by type.
#[derive(Clone, Debug, Default, PartialEq)]
struct Present {
    turns: BTreeSet<u32>,
    calls: BTreeSet<u32>,
    approvals: BTreeSet<u32>,
    leases: BTreeSet<u32>,
    watches: BTreeSet<u32>,
}

fn present(app: &App) -> Present {
    Present {
        turns: app.turns.iter().map(|(id, _)| id.0).collect(),
        calls: app.calls.iter().map(|(id, _)| id.0).collect(),
        approvals: app.approvals.iter().map(|(id, _)| id.0).collect(),
        leases: app.leases.iter().map(|(id, _)| id.0).collect(),
        watches: app.watches.iter().map(|(id, _)| id.0).collect(),
    }
}

/// Who still lives out of the machines in `world`, by the rules of the domain written out
/// again: a turn while it is not closed; a call while the turn is there; an approval while it
/// is asking and its call is there and open; a lease while its call is there and open and the
/// turn is there; a watch while any call is there.
fn model_survivors(world: &App) -> Present {
    let mut now = present(world);
    loop {
        let before = now.clone();
        now.turns.retain(|id| {
            world
                .turns
                .get(&TurnId(*id))
                .is_some_and(|turn| !matches!(turn.machine.get().state(), turn::State::Closed(_)))
        });
        let turn_there = !now.turns.is_empty();
        now.calls.retain(|_| turn_there);
        let calls = now.calls.clone();
        let call_open = |id: &u32| {
            calls.contains(id)
                && world.calls.get(&CallId(*id)).is_some_and(|call| {
                    matches!(
                        call.machine.get().state(),
                        call::State::Running(_) | call::State::Asking(_)
                    )
                })
        };
        now.approvals.retain(|id| {
            call_open(id)
                && world.approvals.get(&CallId(*id)).is_some_and(|approval| {
                    matches!(approval.machine.get().state(), approval::State::Asking(_))
                })
        });
        now.leases.retain(|id| call_open(id) && turn_there);
        if calls.is_empty() {
            now.watches.clear();
        }
        if now == before {
            return now;
        }
    }
}

fn removed_between(before: &Present, after: &Present) -> Vec<(&'static str, u32)> {
    let mut gone = Vec::new();
    let pairs = [
        ("Turn", &before.turns, &after.turns),
        ("Call", &before.calls, &after.calls),
        ("Approval", &before.approvals, &after.approvals),
        ("Lease", &before.leases, &after.leases),
        ("Watch", &before.watches, &after.watches),
    ];
    for (name, before, after) in pairs {
        for id in before.difference(after) {
            gone.push((name, *id));
        }
    }
    gone
}

/// What must end before what: a call's approval and lease before the call, and every call
/// before the turn.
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
    // some seeds run with a step limit so low that rounds stop, in the queue and in the sweep
    let limited = seed.is_multiple_of(3);
    if limited {
        program.cap_steps(random.below(6) as usize);
    }
    let mut before = stamps(&program);
    for step in 0..300 {
        let event = some_event(&mut random, 0);
        let mut snapshot: Option<App> = None;
        let mut mistakes: Vec<String> = Vec::new();
        let mut gone: Vec<(&'static str, u32)> = Vec::new();
        let report =
            program.send_all_watching([event.clone()], &mut |moment, app, report| match moment {
                Moment::Item => {
                    if report.stopped.is_some() {
                        mistakes.push("an item ran after the round had stopped".into());
                    }
                }
                Moment::BeforeSweep => snapshot = Some(app.clone()),
                Moment::AfterSweep => {
                    let Some(world) = &snapshot else {
                        mistakes.push("a sweep ended that did not start".into());
                        return;
                    };
                    let expected = model_survivors(world);
                    let found = present(app);
                    if expected != found {
                        mistakes.push(format!(
                            "a sweep left {found:?} where the rules leave {expected:?}"
                        ));
                    }
                    gone.extend(removed_between(&present(world), &found));
                }
            });
        if let Some(why) = mistakes.first() {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        let mut reported: Vec<(&'static str, u32)> = Vec::new();
        reported.extend(report.removed::<Turn>().iter().map(|id| ("Turn", id.0)));
        reported.extend(report.removed::<Call>().iter().map(|id| ("Call", id.0)));
        reported.extend(
            report
                .removed::<Approval>()
                .iter()
                .map(|id| ("Approval", id.0)),
        );
        reported.extend(report.removed::<Lease>().iter().map(|id| ("Lease", id.0)));
        reported.extend(report.removed::<Watch>().iter().map(|id| ("Watch", id.0)));
        reported.sort_unstable();
        gone.sort_unstable();
        if reported != gone {
            return Err(format!(
                "step {step} {event:?}: the report says {reported:?} ended, the sweeps ended {gone:?}"
            ));
        }
        if let Some(why) = &report.stopped {
            if !limited {
                return Err(format!("step {step} {event:?}: stopped: {why}"));
            }
        }
        if let Err(why) = program.audit() {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        if !limited
            && (!report.broken::<Approval>().is_empty() || !report.broken::<Call>().is_empty())
        {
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
