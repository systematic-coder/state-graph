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
use std::collections::{BTreeMap, BTreeSet};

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

/// Every value of the app, worked out again by a plain loop over the machines, in the order
/// the program works them out: status, open count, title bytes, headline, idle.
fn model_values(app: &App) -> [(&'static str, String); 5] {
    let mut open = 0;
    let mut bytes = 0;
    for (_, call) in app.calls.iter() {
        if matches!(
            call.machine.get().state(),
            call::State::Running(_) | call::State::Asking(_)
        ) {
            open += 1;
        }
        bytes += call.title.len();
    }
    let status = match app.turns.iter().next() {
        None => "no turn".to_string(),
        Some((_, turn)) => {
            let word = match turn.machine.get().state() {
                turn::State::Open(_) => "open",
                turn::State::Ending(_) => "ending",
                turn::State::Closed(_) => "closed",
            };
            format!("turn {:?} is {word}", turn.name)
        }
    };
    [
        ("StatusText", status.clone()),
        ("OpenCount", open.to_string()),
        ("TitleBytes", bytes.to_string()),
        ("Headline", format!("{status}, {open} open")),
        ("Idle", (open == 0).to_string()),
    ]
}

/// What the program holds, in the same form as `model_values`.
fn held_values(program: &Program<App>) -> [(&'static str, String); 5] {
    [
        ("StatusText", program.value::<StatusText>().clone()),
        ("OpenCount", program.value::<OpenCount>().to_string()),
        ("TitleBytes", program.value::<TitleBytes>().to_string()),
        ("Headline", program.value::<Headline>().clone()),
        ("Idle", program.value::<Idle>().to_string()),
    ]
}

type Rows = BTreeMap<CallId, View>;
type Crowds = BTreeMap<CallId, (CallId, bool, bool)>;

/// The value of each call, worked out again by a plain loop over the machines.
fn model_rows(app: &App) -> (Rows, Crowds) {
    let open = app.calls.iter().filter(|(_, call)| call.is_open()).count();
    let turn = app.turns.iter().next().is_some();
    let mut rows = Rows::new();
    let mut crowds = Crowds::new();
    for (id, call) in app.calls.iter() {
        rows.insert(
            *id,
            View {
                title: call.title.clone(),
                open: call.is_open(),
                asking_for_approval: app.approvals.iter().any(|(approval, _)| approval == id),
            },
        );
        crowds.insert(*id, (*id, open > 3, turn));
    }
    (rows, crowds)
}

/// The ids a plain loop says changed: the calls added in the call that are still there, and
/// those whose value is not what it was.
fn model_changed<V: PartialEq>(
    before: &BTreeMap<CallId, V>,
    now: &BTreeMap<CallId, V>,
    added: &[CallId],
) -> Vec<CallId> {
    now.iter()
        .filter(|(id, value)| before.get(id) != Some(value) || added.contains(id))
        .map(|(id, _)| *id)
        .collect()
}

fn run_seed(seed: u64) -> Result<(), String> {
    let mut random = Xorshift(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut program = Program::<App>::new();
    // some seeds run with a step limit so low that rounds stop, in the queue and in the sweep
    let limited = seed.is_multiple_of(3);
    if limited {
        program.cap_steps(random.below(6) as usize);
    }
    let mut values_before = model_values(program.app());
    let (mut rows_before, mut crowds_before) = model_rows(program.app());
    for step in 0..300 {
        let event = some_event(&mut random, 0);
        let mut snapshot: Option<App> = None;
        let mut mistakes: Vec<String> = Vec::new();
        let mut gone: Vec<(&'static str, u32)> = Vec::new();
        let report =
            program.send_all_watching(
                &(),
                [event.clone()],
                &mut |moment, app, report| match moment {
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
                },
            );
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
        if let Err(why) = program.audit(&()) {
            return Err(format!("step {step} {event:?}: {why}"));
        }
        // every value is what a plain loop over the machines gives, and the report lists the
        // values that differ from before the call, in the order they are worked out
        let values_now = model_values(program.app());
        let held = held_values(&program);
        if held != values_now {
            return Err(format!(
                "step {step} {event:?}: the program holds {held:?}, a loop over the machines gives {values_now:?}"
            ));
        }
        let differ: Vec<&str> = values_before
            .iter()
            .zip(&values_now)
            .filter(|(before, now)| before != now)
            .map(|(_, now)| now.0)
            .collect();
        if report.computed_changed != differ {
            return Err(format!(
                "step {step} {event:?}: the report lists {:?} as changed, they are {differ:?}",
                report.computed_changed
            ));
        }
        values_before = values_now;
        let (rows, crowds) = model_rows(program.app());
        let held_rows: Rows = program
            .values_of::<CallView>()
            .map(|(id, row)| (*id, row.clone()))
            .collect();
        let held_crowds: Crowds = program
            .values_of::<Crowd>()
            .map(|(id, row)| (*id, *row))
            .collect();
        if held_rows != rows || held_crowds != crowds {
            return Err(format!(
                "step {step} {event:?}: the program holds rows {held_rows:?} and {held_crowds:?}, a loop over the machines gives {rows:?} and {crowds:?}"
            ));
        }
        let added = report.added::<Call>();
        let rows_changed = model_changed(&rows_before, &rows, added);
        let crowds_changed = model_changed(&crowds_before, &crowds, added);
        if report.each_changed::<CallView>() != rows_changed
            || report.each_changed::<Crowd>() != crowds_changed
        {
            return Err(format!(
                "step {step} {event:?}: the report lists {:?} and {:?} as changed rows, they are {rows_changed:?} and {crowds_changed:?}",
                report.each_changed::<CallView>(),
                report.each_changed::<Crowd>()
            ));
        }
        rows_before = rows;
        crowds_before = crowds;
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
