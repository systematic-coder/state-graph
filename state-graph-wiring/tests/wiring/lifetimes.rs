//! What keeps a machine alive: the sweep that ends machines whose needs are gone, the order it
//! removes them in, and what an ending machine can still say.

use crate::support::*;
use state_graph_wiring::*;

fn call_state(program: &Program<App>, id: u32) -> &call::State {
    match program.app().calls.get(&CallId(id)) {
        Some(call) => call.machine().get().state(),
        None => panic!("no call {id}"),
    }
}

fn asking() -> call::State {
    call::State::Asking(call::Asking)
}

fn running() -> call::State {
    call::State::Running(call::Running)
}

/// A turn 1 with one call, one lease and (when asked) one approval for each given id.
fn turn_with_asking_calls(calls: &[u32]) -> Program<App> {
    let mut program = Program::<App>::new();
    let mut events = vec![Event::Begin(TurnId(1))];
    events.extend(
        calls
            .iter()
            .map(|id| Event::Request(TurnId(1), CallId(*id))),
    );
    let started = program.send(&(), Event::Batch(events));
    assert_eq!(started.added::<Call>().len(), calls.len());
    assert_eq!(started.added::<Lease>().len(), calls.len());
    let asked = program.send(
        &(),
        Event::Batch(calls.iter().map(|id| Event::Ask(CallId(*id))).collect()),
    );
    assert_eq!(asked.added::<Approval>().len(), calls.len());
    assert!(program.audit(&()).is_ok());
    program
}

fn left(report: &Report<App>) -> Vec<(&'static str, u32)> {
    report
        .out
        .iter()
        .filter_map(|out| match out {
            Output::Left(name, id) => Some((*name, *id)),
            _ => None,
        })
        .collect()
}

#[test]
fn an_approval_ends_with_its_call_without_any_message() {
    let mut program = turn_with_asking_calls(&[1]);
    let report = program.send(&(), Event::Cancel(CallId(1)));
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    assert_eq!(report.removed::<Lease>(), [CallId(1)]);
    assert!(program.app().approvals.is_empty());
    // nothing was sent to end the approval: it did not move
    assert!(report.refused::<Approval>().is_empty());
    assert!(report.broken::<Approval>().is_empty());
    assert!(report.moved::<Approval>().is_empty());
    assert!(program.audit(&()).is_ok());
}

#[test]
fn a_call_can_ask_twice() {
    let mut program = turn_with_asking_calls(&[1]);
    // the answer ends the approval in the same round
    let report = program.send(&(), Event::Answer(CallId(1), true));
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    assert_eq!(call_state(&program, 1), &running());
    let report = program.send(&(), Event::Ask(CallId(1)));
    assert_eq!(report.added::<Approval>(), [CallId(1)]);
    assert!(report.refused::<Approval>().is_empty());
    assert_eq!(call_state(&program, 1), &asking());
}

#[test]
fn a_lease_that_needs_two_things_ends_once_when_both_go() {
    let mut program = turn_with_asking_calls(&[1]);
    // the call is cancelled and the turn closes in one round
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Cancel(CallId(1)),
            Event::End(TurnId(1)),
            Event::CloseTurn(TurnId(1)),
        ]),
    );
    assert_eq!(report.removed::<Lease>(), [CallId(1)]);
    assert_eq!(report.removed::<Call>(), [CallId(1)]);
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    assert!(program.audit(&()).is_ok());
}

#[test]
fn cleanup_order_is_by_level_then_higher_id() {
    let mut program = turn_with_asking_calls(&[1, 2, 3]);
    // the turn ends and closes in one round: everything that needs it goes in one sweep
    let report = program.send(
        &(),
        Event::Batch(vec![Event::End(TurnId(1)), Event::CloseTurn(TurnId(1))]),
    );
    // lowest-need types last: approvals and leases read calls (level 2), calls read the turn
    // (level 1), the turn reads nothing (level 0); same level goes in field order; a type's
    // higher id goes first
    assert_eq!(
        left(&report),
        [
            ("Approval", 3),
            ("Approval", 2),
            ("Approval", 1),
            ("Lease", 3),
            ("Lease", 2),
            ("Lease", 1),
            ("Call", 3),
            ("Call", 2),
            ("Call", 1),
            ("Turn", 1),
        ]
    );
    assert_eq!(report.removed::<Call>(), [CallId(3), CallId(2), CallId(1)]);
}

#[test]
fn a_missing_need_ends_the_machine_without_calling_lives_while() {
    let mut program = turn_with_asking_calls(&[1]);
    LEASE_ASKED.with(|asked| asked.set(0));
    let report = program.send(
        &(),
        Event::Batch(vec![Event::End(TurnId(1)), Event::CloseTurn(TurnId(1))]),
    );
    assert_eq!(report.removed::<Lease>(), [CallId(1)]);
    // the turn and the call were marked first, so the lease read a missing need
    assert_eq!(LEASE_ASKED.with(|asked| asked.get()), 0);
}

#[test]
fn a_machine_with_no_needs_ends_when_its_own_state_says_so() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(&(), Event::End(TurnId(1)));
    assert!(report.removed::<Turn>().is_empty());
    let report = program.send(&(), Event::CloseTurn(TurnId(1)));
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    assert!(program.app().turns.is_empty());
}

#[test]
fn on_end_can_send_last_messages() {
    let mut program = turn_with_asking_calls(&[1]);
    let report = program.send(&(), Event::Cancel(CallId(1)));
    // the approval was still asking: it says so, and tells the turn, in the same round
    assert!(report.out.contains(&Output::Withdrawn(CallId(1))));
    assert!(report.out.contains(&Output::Noted));
}

#[test]
fn on_end_runs_after_the_removal() {
    let mut program = turn_with_asking_calls(&[1]);
    let report = program.send(&(), Event::Cancel(CallId(1)));
    // the approval's own last message to itself found nothing: it was already out
    assert_eq!(
        report.ignored::<Approval>(),
        [(Some(CallId(1)), "the approval was already out of the app")]
    );
}

#[test]
fn a_last_message_to_something_that_ends_in_the_same_round_follows_its_gone_policy() {
    let mut program = turn_with_asking_calls(&[1]);
    // the call ends with the turn in the same sweep, after its approval said its last word
    let report = program.send(
        &(),
        Event::Batch(vec![Event::End(TurnId(1)), Event::CloseTurn(TurnId(1))]),
    );
    assert_eq!(report.gone::<Call>().len(), 1);
    assert_eq!(report.gone::<Call>()[0].0, Some(CallId(1)));
    assert_eq!(report.gone::<Call>()[0].1.code(), "call_missing");
}

#[test]
fn removal_waits_for_the_queue() {
    let mut program = turn_with_asking_calls(&[1]);
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Cancel(CallId(1)),
            Event::Answer(CallId(1), true),
        ]),
    );
    // the answer still reached the approval of the call that was just cancelled
    assert_eq!(report.moved::<Approval>(), [CallId(1)]);
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
}

#[test]
fn an_id_can_be_reused_after_removal_and_starts_fresh() {
    let mut program = turn_with_asking_calls(&[1]);
    let _ = program.send(&(), Event::Answer(CallId(1), true));
    let report = program.send(&(), Event::Ask(CallId(1)));
    assert_eq!(report.added::<Approval>(), [CallId(1)]);
    match program.app().approvals.get(&CallId(1)) {
        Some(approval) => assert!(matches!(
            approval.machine().get().state(),
            approval::State::Asking(_)
        )),
        None => panic!("no approval"),
    }
}

#[test]
fn an_id_can_be_reused_by_the_next_event_of_a_send_all() {
    let mut program = turn_with_asking_calls(&[1]);
    let report = program.send_all(&(), [Event::Answer(CallId(1), true), Event::Ask(CallId(1))]);
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    assert_eq!(report.added::<Approval>(), [CallId(1)]);
    assert!(report.refused::<Approval>().is_empty());
    assert_eq!(program.app().approvals.len(), 1);
}

#[test]
fn a_second_message_in_the_same_batch_still_reaches_the_old_holder() {
    let mut program = turn_with_asking_calls(&[1]);
    // removal waits for the queue: the second answer meets the approval that was just answered
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Answer(CallId(1), true),
            Event::Answer(CallId(1), false),
        ]),
    );
    assert_eq!(
        report.refused::<Approval>(),
        [(
            CallId(1),
            Refused::Input(approval::Refusal::AlreadyAnswered)
        )]
    );
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
}

#[test]
fn a_late_message_to_a_reused_id_reaches_the_new_holder() {
    let mut program = turn_with_asking_calls(&[1]);
    let _ = program.send(&(), Event::Answer(CallId(1), true));
    let _ = program.send(&(), Event::Ask(CallId(1)));
    // an answer meant for the first question reaches the second one: ids are not tickets
    let _ = program.send(&(), Event::Answer(CallId(1), false));
    assert_eq!(
        call_state(&program, 1),
        &call::State::Cancelled(call::Cancelled)
    );
}

#[test]
fn ending_one_call_checks_only_its_own_machines() {
    let calls: Vec<u32> = (1..=1_000).collect();
    let mut program = turn_with_asking_calls(&calls);
    // a call that asks refuses `Finish`, so it is cancelled
    let report = program.send(&(), Event::Cancel(CallId(1)));
    assert!(
        report.life_checks <= 6,
        "{} checks for one call",
        report.life_checks
    );
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    assert_eq!(report.removed::<Lease>(), [CallId(1)]);
}

#[test]
fn a_turn_change_checks_everything_that_needs_the_turn_once() {
    let calls: Vec<u32> = (1..=1_000).collect();
    let mut program = turn_with_asking_calls(&calls);
    let report = program.send(&(), Event::Rename(TurnId(1), "renamed".into()));
    // every call and every lease reads the turn, and the turn asks itself
    assert!(
        (2_000..=2_010).contains(&report.life_checks),
        "{} checks",
        report.life_checks
    );
    assert!(report.removed::<Call>().is_empty());
}

#[test]
fn a_chain_two_levels_below_a_change_ends_in_one_sweep() {
    // a restored turn and call touch nothing else: when the turn closes, the call ends because
    // its need is gone, and the approval ends because the call is marked: nothing was touched
    // at the approval or the call except the turn
    let mut program = Program::<App>::new();
    let _ = program.send(
        &(),
        Event::Batch(vec![
            Event::Restore(TurnId(1), turn::State::Ending(turn::Ending)),
            Event::RestoreCall(CallId(1), running()),
        ]),
    );
    let _ = program.send(&(), Event::Ask(CallId(1)));
    assert_eq!(program.app().approvals.len(), 1);
    let report = program.send(&(), Event::CloseTurn(TurnId(1)));
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    assert_eq!(report.removed::<Call>(), [CallId(1)]);
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    assert!(program.audit(&()).is_ok());
}
