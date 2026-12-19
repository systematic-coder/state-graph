//! `Attached`: outside data that lives exactly as long as its machine, on the real program.
use crate::support::*;
use state_graph_wiring::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A value that counts its own drop, as a cancel or a wipe would.
struct Work {
    name: &'static str,
    log: Rc<RefCell<Vec<String>>>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.log.borrow_mut().push(format!("dropped {}", self.name));
    }
}

type Log = Rc<RefCell<Vec<String>>>;

fn work(name: &'static str, log: &Log) -> Work {
    Work {
        name,
        log: log.clone(),
    }
}

/// Follows a report for the turns, starting a `Work` for each one and counting the starts.
fn follow_turns(
    attached: &mut Attached<App, Turn, Work>,
    program: &Program<App>,
    report: &Report<App>,
    log: &Log,
    starts: &Cell<u32>,
) {
    for id in attached.follow(program, report) {
        starts.set(starts.get() + 1);
        log.borrow_mut().push("started".into());
        assert!(attached.put(program, id, work("turn", log)).is_ok());
    }
}

fn close_turn(id: u32) -> Vec<Event> {
    vec![Event::End(TurnId(id)), Event::CloseTurn(TurnId(id))]
}

#[test]
fn work_for_an_added_machine_is_started_once() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 1);
    assert_eq!(attached.len(), 1);
    assert!(attached.get(&TurnId(1)).is_some());
    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 1);
    let report = program.send(&(), Event::Rename(TurnId(1), "x".into()));
    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 1);
}

#[test]
fn an_id_that_is_not_put_has_no_outside_work_and_is_handed_back_once() {
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    assert_eq!(attached.follow(&program, &report), [TurnId(1)]);
    assert!(attached.is_empty());
    let report = program.send(&(), Event::Rename(TurnId(1), "x".into()));
    assert!(attached.follow(&program, &report).is_empty());
}

#[test]
fn iter_mut_changes_every_value_in_id_order() {
    let log = Log::default();
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Call, Work>::new();
    let report = program.send_all(
        &(),
        [
            Event::Begin(TurnId(1)),
            Event::Request(TurnId(1), CallId(2)),
            Event::Request(TurnId(1), CallId(1)),
        ],
    );
    for id in attached.follow(&program, &report) {
        assert!(attached.put(&program, id, work("call", &log)).is_ok());
    }
    let mut seen = Vec::new();
    for (id, value) in attached.iter_mut() {
        seen.push(*id);
        value.name = "changed";
    }
    assert_eq!(seen, [CallId(1), CallId(2)]);
    assert!(attached.iter().all(|(_, value)| value.name == "changed"));
}

#[test]
fn a_removed_machines_value_is_dropped() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    follow_turns(&mut attached, &program, &report, &log, &starts);
    let report = program.send_all(&(), close_turn(1));
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    assert_eq!(*log.borrow(), ["started"]);
    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(*log.borrow(), ["started", "dropped turn"]);
    assert!(attached.is_empty());
}

#[test]
fn an_id_used_again_in_one_call_drops_the_old_value_and_starts_a_new_one() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    follow_turns(&mut attached, &program, &report, &log, &starts);

    let mut events = close_turn(1);
    events.push(Event::Begin(TurnId(1)));
    let report = program.send_all(&(), events);
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    assert_eq!(report.added::<Turn>(), [TurnId(1)]);
    assert!(program.app().turns.contains(&TurnId(1)));

    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 2);
    assert_eq!(*log.borrow(), ["started", "dropped turn", "started"]);
    assert_eq!(attached.len(), 1);
}

#[test]
fn a_machine_added_and_removed_in_one_call_is_never_started() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let mut events = vec![Event::Begin(TurnId(1))];
    events.extend(close_turn(1));
    let report = program.send_all(&(), events);
    assert_eq!(report.added::<Turn>(), [TurnId(1)]);
    assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
    follow_turns(&mut attached, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 0);
    assert!(log.borrow().is_empty());
    assert!(attached.is_empty());
}

#[test]
fn put_for_a_missing_machine_is_refused_and_handed_back() {
    let log = Log::default();
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let Err(back) = attached.put(&program, TurnId(1), work("late", &log)) else {
        panic!("a value was kept for a machine that is not there");
    };
    assert_eq!(back.name, "late");
    assert!(attached.is_empty());
    assert!(log.borrow().is_empty(), "handed back, not dropped");

    let _ = program.send(&(), Event::Begin(TurnId(1)));
    assert!(attached.put(&program, TurnId(1), back).is_ok());
    assert_eq!(attached.len(), 1);
    // a second put replaces the first, which is dropped
    assert!(attached
        .put(&program, TurnId(1), work("second", &log))
        .is_ok());
    assert_eq!(*log.borrow(), ["dropped late"]);
}

#[test]
fn take_and_put_move_a_value_from_a_job_to_its_screen() {
    let log = Log::default();
    let mut program = Program::<App>::new();
    // the job is the approval, the screen is its call
    let mut jobs = Attached::<App, Approval, Work>::new();
    let mut screens = Attached::<App, Call, Work>::new();
    let _ = program.send(&(), Event::Begin(TurnId(1)));
    let _ = program.send(&(), Event::Request(TurnId(1), CallId(1)));
    let report = program.send(&(), Event::Ask(CallId(1)));
    for id in jobs.follow(&program, &report) {
        assert!(jobs.put(&program, id, work("key", &log)).is_ok());
    }
    assert_eq!(jobs.len(), 1);

    // the job has a result: it goes to the screen
    let Some(key) = jobs.take(&CallId(1)) else {
        panic!("the job has no value");
    };
    assert!(screens.put(&program, CallId(1), key).is_ok());
    assert!(log.borrow().is_empty());

    let report = program.send(&(), Event::Answer(CallId(1), true));
    assert_eq!(report.removed::<Approval>(), [CallId(1)]);
    let _ = jobs.follow(&program, &report);
    let _ = screens.follow(&program, &report);
    assert!(jobs.is_empty());
    assert!(log.borrow().is_empty(), "the value outlives the job");
    assert!(screens.get(&CallId(1)).is_some());

    let report = program.send_all(&(), close_turn(1));
    assert_eq!(report.removed::<Call>(), [CallId(1)]);
    let _ = screens.follow(&program, &report);
    assert_eq!(*log.borrow(), ["dropped key"]);
}

#[test]
fn skipping_one_follow_still_leaves_exactly_the_live_machines() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let mut program = Program::<App>::new();
    let mut attached = Attached::<App, Turn, Work>::new();
    let report = program.send(&(), Event::Begin(TurnId(1)));
    follow_turns(&mut attached, &program, &report, &log, &starts);

    // this report is never followed: turn 1 goes
    let _unfollowed = program.send_all(&(), close_turn(1));
    let report = program.send(&(), Event::Begin(TurnId(2)));
    follow_turns(&mut attached, &program, &report, &log, &starts);
    let ids: Vec<_> = attached.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [TurnId(2)]);
    assert_eq!(*log.borrow(), ["started", "dropped turn", "started"]);
}

#[test]
fn restored_machines_start_their_work_when_followed() {
    let (log, starts) = (Log::default(), Cell::new(0));
    let (program, report) = Program::<App>::restored(&(), |out| {
        App::door(
            out,
            Event::Restore(TurnId(1), turn::State::Open(turn::Open)),
        );
        App::door(
            out,
            Event::RestoreCall(CallId(1), call::State::Running(call::Running)),
        );
    });
    let mut turns = Attached::<App, Turn, Work>::new();
    follow_turns(&mut turns, &program, &report, &log, &starts);
    assert_eq!(starts.get(), 1);
    let mut calls = Attached::<App, Call, Work>::new();
    for id in calls.follow(&program, &report) {
        assert_eq!(id, CallId(1));
        let call = program
            .machines::<Call>()
            .get(&id)
            .map(|call| call.title.clone());
        assert_eq!(call.as_deref(), Some("restored"));
        assert!(calls.put(&program, id, work("call", &log)).is_ok());
    }
    assert_eq!(calls.len(), 1);
}
