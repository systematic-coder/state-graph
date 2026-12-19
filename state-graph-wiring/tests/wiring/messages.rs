//! Effects become messages: sending, editing, emitting, and what the report lists.

use crate::support::*;
use state_graph_wiring::*;

fn call_state(program: &Program<App>, id: u32) -> &call::State {
    match program.app().calls.get(&CallId(id)) {
        Some(call) => call.machine().get().state(),
        None => panic!("no call {id}"),
    }
}

fn turn_state(program: &Program<App>, id: u32) -> &turn::State {
    match program.app().turns.get(&TurnId(id)) {
        Some(turn) => turn.machine().get().state(),
        None => panic!("no turn {id}"),
    }
}

fn running() -> call::State {
    call::State::Running(call::Running)
}

fn cancelled() -> call::State {
    call::State::Cancelled(call::Cancelled)
}

/// A turn 1 with one call for each given id, all running.
fn turn_with_calls(calls: &[u32]) -> Program<App> {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let requests = calls
        .iter()
        .map(|id| Event::Request(TurnId(1), CallId(*id)))
        .collect::<Vec<_>>();
    let report = program.send_all(&(), requests);
    assert_eq!(report.added::<Call>().len(), calls.len());
    program
}

#[test]
fn ending_a_turn_cancels_every_call() {
    let mut program = turn_with_calls(&[1, 2, 3]);
    let report = program.send(&(), Event::End(TurnId(1)));
    for id in 1..=3 {
        assert_eq!(call_state(&program, id), &cancelled());
    }
    assert_eq!(report.moved::<Call>(), [CallId(1), CallId(2), CallId(3)]);
    assert_eq!(report.moved::<Turn>(), [TurnId(1)]);
}

#[test]
fn every_reaches_a_machine_whose_start_was_already_waiting() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Request(TurnId(1), CallId(2)),
            Event::End(TurnId(1)),
        ]),
    );
    assert_eq!(call_state(&program, 1), &cancelled());
    assert_eq!(call_state(&program, 2), &cancelled());
    assert_eq!(report.moved::<Call>(), [CallId(1), CallId(2)]);
}

#[test]
fn a_message_sent_after_every_arrives_after_it() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::CancelAllThenFinish(CallId(1)));
    // Cancel first, so the finish that follows finds a call that is already over.
    assert_eq!(call_state(&program, 1), &cancelled());
    assert_eq!(report.moved::<Call>(), [CallId(1)]);
}

#[test]
fn every_with_no_machines_does_nothing() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(&(), Event::End(TurnId(1)));
    assert!(report.moved::<Call>().is_empty());
    assert!(report.gone::<Call>().is_empty());
    assert!(report.ignored::<Call>().is_empty());
    // the end itself, and the one `send` that turned into no messages
    assert_eq!(report.steps, 2);
}

#[test]
fn the_door_can_send_to_every_machine() {
    let mut program = turn_with_calls(&[1, 2]);
    let report = program.send(&(), Event::CancelAll);
    assert_eq!(call_state(&program, 1), &cancelled());
    assert_eq!(call_state(&program, 2), &cancelled());
    assert_eq!(report.moved::<Call>(), [CallId(1), CallId(2)]);
    assert!(report.moved::<Turn>().is_empty());
}

#[test]
fn a_message_to_a_missing_target_is_ignored_with_its_reason() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::Finish(CallId(9)));
    assert_eq!(
        report.ignored::<Call>(),
        [(Some(CallId(9)), "call removed before its retry")]
    );
    assert!(report.moved::<Call>().is_empty());
    assert!(report.gone::<Call>().is_empty());
}

#[test]
fn a_message_to_a_missing_target_can_be_reported_as_a_code() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::FinishOrReport(CallId(9)));
    let codes = report
        .gone::<Call>()
        .iter()
        .map(|(id, code)| (*id, code.code()))
        .collect::<Vec<_>>();
    assert_eq!(codes, [(Some(CallId(9)), "call_missing")]);
    assert!(report.ignored::<Call>().is_empty());
}

#[test]
fn an_edit_of_a_missing_struct_follows_its_gone() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::Title(CallId(7), "x".into()));
    assert_eq!(
        report.ignored::<Call>(),
        [(Some(CallId(7)), "the call is gone")]
    );
    assert!(report.edited::<Call>().is_empty());
}

#[test]
fn the_effects_of_one_move_are_routed_in_reaction_order() {
    let mut program = turn_with_calls(&[]);
    let report = program.send(&(), Event::End(TurnId(1)));
    // `turn_ended` is declared before `ended_note`.
    assert_eq!(report.out, [Output::Ended, Output::Note(7)]);
}

#[test]
fn a_refused_input_is_reported_with_the_machines_own_code() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::Grant(CallId(1)));
    assert_eq!(
        report.refused::<Call>(),
        [(CallId(1), Refused::Input(call::Refusal::NotAsking))]
    );
    assert!(report.moved::<Call>().is_empty());
    assert_eq!(call_state(&program, 1), &running());
}

#[test]
fn an_unchanged_answer_changes_nothing_and_is_not_listed() {
    let mut program = turn_with_calls(&[1]);
    let _ = program.send(&(), Event::Cancel(CallId(1)));
    let report = program.send(&(), Event::Cancel(CallId(1)));
    assert!(report.moved::<Call>().is_empty());
    assert!(report.refused::<Call>().is_empty());
    assert!(report.ignored::<Call>().is_empty());
    assert_eq!(call_state(&program, 1), &cancelled());
}

#[test]
fn a_move_that_only_changes_shared_data_counts_as_a_change() {
    let (mut program, _) = Program::<App>::restored(&(), |out| {
        out.restore::<Ledger>(
            LedgerId(1),
            Ledger {
                machine: Locked::at(ledger::State::Open(ledger::Open), Books { entries: 0 }),
            },
        );
    });
    let report = program.send(&(), Event::Book(LedgerId(1)));
    assert_eq!(report.moved::<Ledger>(), [LedgerId(1)]);
    let entries = program
        .app()
        .ledgers
        .get(&LedgerId(1))
        .map(|ledger| ledger.machine().get().shared().map(|books| books.entries));
    assert_eq!(entries, Some(Some(1)));
}

#[test]
fn edit_changes_data_and_lists_edited_not_moved() {
    let mut program = turn_with_calls(&[3]);
    let report = program.send(&(), Event::Title(CallId(3), "x".into()));
    assert_eq!(report.edited::<Call>(), [CallId(3)]);
    assert!(report.moved::<Call>().is_empty());
    let title = program
        .app()
        .calls
        .get(&CallId(3))
        .map(|call| call.title.clone());
    assert_eq!(title.as_deref(), Some("x"));
}

#[test]
fn edit_cannot_swap_in_another_machine() {
    let mut program = turn_with_calls(&[1]);
    let other = call_in(call::State::Finished(call::Finished), "other", None);
    let report = program.send_all(
        &(),
        [
            Event::PutInAnotherMachine(CallId(1)),
            Event::PutInAnotherStruct(CallId(1), other),
            Event::TradeMachines(CallId(1)),
        ],
    );
    assert_eq!(report.edited::<Call>(), [CallId(1), CallId(1), CallId(1)]);
    assert_eq!(call_state(&program, 1), &running());
    assert!(report.moved::<Call>().is_empty());
    // the struct's data is what the closure left; only the machine is the program's
    let title = program
        .app()
        .calls
        .get(&CallId(1))
        .map(|call| call.title.clone());
    assert_eq!(title.as_deref(), Some("other"));
}

#[test]
fn emit_collects_outputs_in_the_order_they_were_pushed() {
    let mut program = turn_with_calls(&[]);
    let report = program.send(
        &(),
        Event::Batch(vec![Event::Say(1, 2), Event::End(TurnId(1))]),
    );
    assert_eq!(
        report.out,
        [
            Output::Note(1),
            Output::Note(2),
            Output::Ended,
            Output::Note(7)
        ]
    );
}

#[test]
fn an_effect_can_emit_and_the_host_answers_through_the_door() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::NewJob(JobId(1)));
    let first = program.send(&(), Event::Launch(JobId(1)));
    assert_eq!(first.out, [Output::Start(JobId(1))]);
    assert_eq!(first.moved::<Job>(), [JobId(1)]);

    let second = program.send(&(), Event::Started(JobId(1), 42));
    assert_eq!(second.edited::<Job>(), [JobId(1)]);
    assert_eq!(second.moved::<Job>(), [JobId(1)]);
    let job = program.app().jobs.get(&JobId(1));
    assert_eq!(job.and_then(|job| job.handle), Some(42));
    assert!(
        job.is_some_and(|job| job.machine().get().state() == &job::State::Running(job::Running))
    );
}

#[test]
fn the_second_event_of_send_all_sees_what_the_first_one_caused() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    // The request starts call 1 only when its round is over, so the finish must come in a
    // later round to find it.
    let report = program.send_all(
        &(),
        [
            Event::Request(TurnId(1), CallId(1)),
            Event::Finish(CallId(1)),
        ],
    );
    assert_eq!(report.added::<Call>(), [CallId(1)]);
    assert_eq!(report.moved::<Call>(), [CallId(1)]);
    assert!(report.ignored::<Call>().is_empty());
    assert_eq!(
        call_state(&program, 1),
        &call::State::Finished(call::Finished)
    );

    // In one round the same two events miss: the finish runs before the call exists.
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Request(TurnId(1), CallId(1)),
            Event::Finish(CallId(1)),
        ]),
    );
    assert_eq!(report.ignored::<Call>().len(), 1);
    assert_eq!(call_state(&program, 1), &running());
}

#[test]
fn stepping_a_machine_in_a_clone_leaves_the_original_alone() {
    let original = turn_with_calls(&[1, 2]);
    let mut copy = original.clone();
    let report = copy.send(&(), Event::End(TurnId(1)));
    assert_eq!(report.moved::<Call>(), [CallId(1), CallId(2)]);
    assert_eq!(call_state(&copy, 1), &cancelled());
    assert_eq!(turn_state(&copy, 1), &turn::State::Ending(turn::Ending));

    assert_eq!(call_state(&original, 1), &running());
    assert_eq!(call_state(&original, 2), &running());
    assert_eq!(turn_state(&original, 1), &turn::State::Open(turn::Open));

    // and the other way round
    let mut original = original;
    let _ = original.send(&(), Event::Cancel(CallId(2)));
    assert_eq!(call_state(&original, 2), &cancelled());
    assert_eq!(call_state(&copy, 2), &cancelled());
    let _ = copy.send(&(), Event::Begin(TurnId(5)));
    assert!(!original.app().turns.contains(&TurnId(5)));
}

#[test]
fn restoring_a_machine_runs_no_effect() {
    let mut program = Program::<App>::new();
    // A turn put back in `Ending` is not a turn that has just ended: nothing cancels the call.
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Restore(TurnId(1), turn::State::Ending(turn::Ending)),
            Event::RestoreCall(CallId(1), running()),
        ]),
    );
    assert_eq!(report.restored::<Turn>(), [TurnId(1)]);
    assert_eq!(report.restored::<Call>(), [CallId(1)]);
    assert!(report.out.is_empty());
    assert!(report.moved::<Call>().is_empty());
    assert_eq!(call_state(&program, 1), &running());
    assert_eq!(report.steps, 2);

    // The same state reached by an input does run the effects.
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::End(TurnId(1)));
    assert_eq!(report.moved::<Call>(), [CallId(1)]);
    // the call is cancelled, so the lease that needs it open ends after it
    assert_eq!(
        report.out,
        [Output::Ended, Output::Note(7), Output::Left("Lease", 1)]
    );
}

#[test]
fn a_started_machine_runs_no_effect_either() {
    let mut program = Program::<App>::new();
    let report = program.send(&(), Event::NewJob(JobId(1)));
    assert!(report.out.is_empty());
    assert_eq!(report.steps, 1);
}

#[test]
fn the_report_prints_what_it_listed() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Finish(CallId(9)),
            Event::FinishOrReport(CallId(8)),
            Event::Title(CallId(1), "x".into()),
            Event::Cancel(CallId(1)),
        ]),
    );
    let text = format!("{report:?}");
    for word in [
        "ignored",
        "gone",
        "edited",
        "moved",
        "gone: [(Some(CallId(8))",
    ] {
        assert!(text.contains(word), "{word} missing from {text}");
    }
}

#[test]
fn a_move_to_the_same_state_runs_its_effects_but_is_not_listed_as_moved() {
    let mut program = turn_with_calls(&[]);
    // `Open + Request => Open` moves to an equal state with equal data, and admits a call.
    let report = program.send(&(), Event::Request(TurnId(1), CallId(1)));
    assert_eq!(report.added::<Call>(), [CallId(1)]);
    assert!(report.moved::<Turn>().is_empty());
    assert_eq!(turn_state(&program, 1), &turn::State::Open(turn::Open));
}

#[test]
fn an_answer_reaches_the_call_that_asked() {
    let mut program = turn_with_calls(&[1, 2]);
    let report = program.send_all(&(), [Event::Ask(CallId(1)), Event::Ask(CallId(2))]);
    assert_eq!(report.added::<Approval>(), [CallId(1), CallId(2)]);
    assert_eq!(call_state(&program, 1), &call::State::Asking(call::Asking));

    let report = program.send(&(), Event::Answer(CallId(1), true));
    assert_eq!(call_state(&program, 1), &running());
    assert_eq!(call_state(&program, 2), &call::State::Asking(call::Asking));
    assert_eq!(report.moved::<Call>(), [CallId(1)]);
    assert!(report.broken::<Call>().is_empty());

    let _ = program.send(&(), Event::Answer(CallId(2), false));
    assert_eq!(call_state(&program, 2), &cancelled());
}

#[test]
fn a_second_turn_is_refused_because_calls_read_the_one_turn() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(&(), Event::Begin(TurnId(2)));
    assert_eq!(
        report.refused::<Turn>(),
        [(TurnId(2), Refused::Start(StartRefusal::OnlyOne))]
    );
}

#[test]
fn a_refusal_can_be_matched_and_has_the_full_code() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(&(), Event::Grant(CallId(1)));
    let [(id, refused)] = report.refused::<Call>() else {
        panic!("{report:?}");
    };
    assert_eq!(*id, CallId(1));
    if let Refused::Input(call::Refusal::NotAsking) = refused {
    } else {
        panic!("{refused:?}");
    }
    assert_eq!(refused.code(), "wiring.call.not_asking");
}

#[test]
fn a_refused_start_is_matched_as_a_start_with_a_fixed_code() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(&(), Event::Begin(TurnId(1)));
    let [(id, refused)] = report.refused::<Turn>() else {
        panic!("{report:?}");
    };
    assert_eq!(*id, TurnId(1));
    if let Refused::Start(StartRefusal::Duplicate) = refused {
    } else {
        panic!("{refused:?}");
    }
    assert_eq!(refused.code(), "wiring.start.duplicate");
}

#[test]
fn every_start_refusal_has_its_own_fixed_code() {
    let codes = [
        (
            StartRefusal::WrongStartState,
            "wiring.start.wrong_start_state",
        ),
        (StartRefusal::Duplicate, "wiring.start.duplicate"),
        (StartRefusal::OnlyOne, "wiring.start.only_one"),
        (StartRefusal::ParentMissing, "wiring.start.parent_missing"),
        (StartRefusal::NotItsStarter, "wiring.start.not_its_starter"),
    ];
    for (reason, code) in codes {
        assert_eq!(reason.code(), code);
    }
}

#[test]
fn all_refused_lists_every_type_in_order_with_the_full_code() {
    let mut program = turn_with_calls(&[1]);
    let report = program.send(
        &(),
        Event::Batch(vec![
            Event::Grant(CallId(1)),
            Event::Begin(TurnId(1)),
            Event::Grant(CallId(1)),
        ]),
    );
    let lines: Vec<String> = report.all_refused().iter().map(|r| r.to_string()).collect();
    assert_eq!(
        lines,
        [
            "Call CallId(1): wiring.call.not_asking",
            "Turn TurnId(1): wiring.start.duplicate",
            "Call CallId(1): wiring.call.not_asking",
        ]
    );
    let first = &report.all_refused()[0];
    assert_eq!(
        (first.machine, first.code),
        ("Call", "wiring.call.not_asking")
    );
    assert_eq!(report.refused::<Call>().len(), 2);
    let quiet = program.send(&(), Event::Rename(TurnId(1), "x".into()));
    assert!(quiet.all_refused().is_empty());
}

#[test]
fn a_refusal_can_be_named_from_the_machine_type_alone() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let report = program.send(&(), Event::Begin(TurnId(2)));
    let only: Vec<(TurnId, RefusedOf<Turn>)> = report.refused::<Turn>().to_vec();
    assert_eq!(only, [(TurnId(2), Refused::Start(StartRefusal::OnlyOne))]);
}
