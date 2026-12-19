//! Machines that carry shared data beside their state, and structs the derives read in other shapes.
use crate::support::*;
use state_graph_wiring::*;

fn entries(program: &Program<App>, id: u32) -> Option<u32> {
    match program.app().ledgers.get(&LedgerId(id)) {
        Some(ledger) => ledger.machine().get().shared().map(|books| books.entries),
        None => panic!("no ledger {id}"),
    }
}

#[test]
fn spawn_keeps_the_shared_data_it_is_given() {
    let mut program = Program::<App>::new();
    let report = program.send(&(), Event::OpenLedger(LedgerId(1), Books { entries: 3 }));
    assert_eq!(report.added::<Ledger>(), [LedgerId(1)]);
    assert_eq!(entries(&program, 1), Some(3));
}

#[test]
fn restore_keeps_the_shared_data_and_the_state() {
    let (program, report) = Program::<App>::restored(&(), |out| {
        out.restore::<Ledger>(
            LedgerId(2),
            Ledger {
                machine: Locked::at(ledger::State::Open(ledger::Open), Books { entries: 5 }),
            },
        );
        out.restore::<Ledger>(
            LedgerId(3),
            Ledger {
                machine: Locked::at(ledger::State::Closed(ledger::Closed), Books { entries: 9 }),
            },
        );
    });
    assert_eq!(report.restored::<Ledger>(), [LedgerId(2), LedgerId(3)]);
    assert_eq!(entries(&program, 2), Some(5));
    // A final state declared `except` has no shared data to read.
    assert_eq!(entries(&program, 3), None);
}

#[test]
fn a_clone_of_a_program_keeps_its_shared_data() {
    let mut program = Program::<App>::new();
    let _ = program.send(&(), Event::OpenLedger(LedgerId(1), Books { entries: 3 }));
    let clone = program.clone();
    assert_eq!(entries(&clone, 1), Some(3));
}

/// A tuple struct holds a machine, and a tuple struct is an app.
#[test]
fn tuple_structs_work_for_the_machine_and_for_the_app() {
    #[derive(HoldsMachine)]
    #[machine(id = u8)]
    struct Wrapped(Locked<ledger::Ledger>);

    impl Wired<Shelf> for Wrapped {
        type Needs = state_graph_wiring::Nothing;
        fn lives_while(&self, (): ()) -> bool {
            true
        }

        type StartedBy = Outside;
        fn on_effect(
            &self,
            _id: &u8,
            _out: &mut Outbox<Shelf, Self>,
            effect: state_graph::NoEffect,
        ) {
            match effect {}
        }
    }

    #[derive(Default, Wiring)]
    struct Shelf(Machines<Wrapped>);

    impl Door for Shelf {
        type Facts = ();
        type Event = u8;
        type Out = ();
        fn door(out: &mut Outbox<Shelf, Outside>, id: u8) {
            out.spawn::<Wrapped>(
                id,
                ledger::State::Open(ledger::Open),
                Books::default(),
                Wrapped,
            );
        }
    }

    let mut program = Program::<Shelf>::new();
    let report = program.send(&(), 4);
    assert_eq!(report.added::<Wrapped>(), [4]);
    let held = program
        .app()
        .0
        .get(&4)
        .map(|wrapped| wrapped.machine().get().state());
    assert_eq!(held, Some(&ledger::State::Open(ledger::Open)));
}
