//! Starting machines from the door, restoring saved ones, and what the report says.
mod support;

use state_graph::NoShared;
use state_graph_wiring::*;
use support::*;

fn turn_state(program: &Program<App>, id: u32) -> &turn::State {
    match program.app().turns.get(&TurnId(id)) {
        Some(turn) => turn.machine().get().state(),
        None => panic!("no turn {id}"),
    }
}

fn call_of(program: &Program<App>, id: u32) -> &Call {
    match program.app().calls.get(&CallId(id)) {
        Some(call) => call,
        None => panic!("no call {id}"),
    }
}

#[test]
fn a_machine_starts_from_an_outside_event() {
    let mut program = Program::<App>::new();
    let report = program.send(Event::Begin(TurnId(1)));
    assert_eq!(turn_state(&program, 1), &turn::State::Open(turn::Open));
    assert_eq!(report.added::<Turn>(), [TurnId(1)]);
}

#[test]
fn starting_an_id_that_exists_is_refused_and_reported() {
    let mut program = Program::<App>::new();
    let _ = program.send(Event::Begin(TurnId(1)));
    let _ = program.send(Event::Restore(TurnId(2), turn::State::Ending(turn::Ending)));
    let report = program.send(Event::Begin(TurnId(1)));
    assert_eq!(report.refused::<Turn>(), [(TurnId(1), "duplicate")]);
    assert!(report.added::<Turn>().is_empty());
    assert_eq!(program.app().turns.len(), 2);
    assert_eq!(turn_state(&program, 1), &turn::State::Open(turn::Open));
}

#[test]
fn starting_in_a_state_that_is_not_the_start_state_is_refused() {
    let mut program = Program::<App>::new();
    let report = program.send(Event::BeginIn(TurnId(2), turn::State::Closed(turn::Closed)));
    assert_eq!(report.refused::<Turn>(), [(TurnId(2), "wrong_start_state")]);
    assert!(!program.app().turns.contains(&TurnId(2)));
}

#[test]
fn restored_builds_a_program_from_saved_machines() {
    let (program, report) = Program::<App>::restored(|out| {
        out.restore::<Turn>(
            TurnId(1),
            Turn {
                machine: Locked::at(turn::State::Ending(turn::Ending), NoShared),
            },
        );
        out.restore::<Call>(
            CallId(4),
            call_in(call::State::Asking(call::Asking), "build", None),
        );
    });
    assert_eq!(turn_state(&program, 1), &turn::State::Ending(turn::Ending));
    let call = call_of(&program, 4);
    assert_eq!(
        call.machine().get().state(),
        &call::State::Asking(call::Asking)
    );
    assert_eq!((call.title.as_str(), call.parent), ("build", None));
    assert_eq!(report.restored::<Turn>(), [TurnId(1)]);
    assert_eq!(report.restored::<Call>(), [CallId(4)]);
    assert_eq!(report.added::<Turn>(), [TurnId(1)]);
    assert_eq!(report.added::<Call>(), [CallId(4)]);
    assert!(report.out.is_empty());
    assert!(program.app().approvals.is_empty());
}

#[test]
fn restoring_an_id_twice_is_refused() {
    let (program, report) = Program::<App>::restored(|out| {
        for state in [
            turn::State::Ending(turn::Ending),
            turn::State::Closed(turn::Closed),
        ] {
            out.restore::<Turn>(
                TurnId(1),
                Turn {
                    machine: Locked::at(state, NoShared),
                },
            );
        }
    });
    assert_eq!(report.refused::<Turn>(), [(TurnId(1), "duplicate")]);
    assert_eq!(report.restored::<Turn>(), [TurnId(1)]);
    assert_eq!(turn_state(&program, 1), &turn::State::Ending(turn::Ending));
}

#[test]
fn restore_works_from_a_door_event_too() {
    let mut program = Program::<App>::new();
    let report = program.send(Event::Restore(TurnId(7), turn::State::Ending(turn::Ending)));
    assert_eq!(report.restored::<Turn>(), [TurnId(7)]);
    assert_eq!(turn_state(&program, 7), &turn::State::Ending(turn::Ending));
}

#[test]
fn spawn_ignores_a_machine_made_elsewhere() {
    let mut program = Program::<App>::new();
    let report = program.send(Event::BeginSwapped(TurnId(1)));
    assert_eq!(report.added::<Turn>(), [TurnId(1)]);
    assert_eq!(turn_state(&program, 1), &turn::State::Open(turn::Open));
}

#[test]
fn a_program_and_its_report_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Program<App>>();
    is_send::<Report<App>>();
}

#[test]
fn send_all_with_no_events_does_nothing() {
    let mut program = Program::<App>::new();
    let report = program.send_all(Vec::new());
    assert!(report.added::<Turn>().is_empty());
    assert!(report.out.is_empty());
    assert!(program.app().turns.is_empty());
}

#[test]
fn an_app_with_no_machines_builds_and_runs() {
    #[derive(Default, Wiring)]
    struct Empty;
    impl Door for Empty {
        type Event = ();
        type Out = ();
        fn door(_out: &mut Outbox<Empty, Outside>, (): ()) {}
    }
    let mut program = Program::<Empty>::new();
    let report = program.send(());
    assert!(report.out.is_empty());
    let (_program, report) = Program::<Empty>::restored(|_| {});
    assert!(report.out.is_empty());
}

#[test]
fn id_zero_is_a_normal_id() {
    let mut program = Program::<App>::new();
    let report = program.send(Event::Begin(TurnId(0)));
    assert_eq!(report.added::<Turn>(), [TurnId(0)]);
    assert_eq!(turn_state(&program, 0), &turn::State::Open(turn::Open));
    assert!(program.app().turns.contains(&TurnId(0)));
}

#[test]
fn send_all_runs_each_event_to_the_end_before_the_next() {
    let mut program = Program::<App>::new();
    let report = program.send_all([Event::Begin(TurnId(1)), Event::Begin(TurnId(2))]);
    assert_eq!(report.added::<Turn>(), [TurnId(1), TurnId(2)]);
    let ids: Vec<_> = program.app().turns.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [TurnId(1), TurnId(2)]);
}

#[test]
fn a_program_can_be_cloned_and_the_clone_runs_alone() {
    let mut program = Program::<App>::new();
    let _ = program.send(Event::Begin(TurnId(1)));
    let mut clone = program.clone();
    let _ = clone.send(Event::Begin(TurnId(2)));
    assert_eq!(clone.app().turns.len(), 2);
    assert_eq!(program.app().turns.len(), 1);
}

#[test]
fn holds_machine_gives_machine_and_both_accessors() {
    let mut turn = Turn {
        machine: Locked::at(turn::State::Open(turn::Open), NoShared),
    };
    assert_eq!(turn.machine().get().state(), &turn::State::Open(turn::Open));
    let locked: &mut Locked<turn::Turn> = turn.machine_mut();
    assert_eq!(locked.get().state(), &turn::State::Open(turn::Open));
}

#[test]
fn the_report_prints_every_list_that_is_not_empty() {
    let mut program = Program::<App>::new();
    let _ = program.send(Event::Begin(TurnId(1)));
    let report = program.send(Event::Begin(TurnId(1)));
    let text = format!("{report:?}");
    assert!(text.contains("Turn"), "{text}");
    assert!(text.contains("duplicate"), "{text}");
    assert!(!text.contains("added"), "{text}");
}

#[test]
fn a_machine_started_later_gets_a_later_spawn_stamp() {
    let mut program = Program::<App>::new();
    let _ = program.send(Event::Begin(TurnId(1)));
    let _ = program.send(Event::Begin(TurnId(2)));
    let first = program.app().turns.spawn_stamp(&TurnId(1));
    let second = program.app().turns.spawn_stamp(&TurnId(2));
    assert!(first < second);
}
