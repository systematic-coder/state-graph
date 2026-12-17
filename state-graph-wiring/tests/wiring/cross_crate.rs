//! A machine and its struct come from another crate; the app and its wiring are written here.
use state_graph_wiring::*;
use wiring_fixture::{gate, Gate};

#[derive(Default, Wiring)]
struct Site {
    gates: Machines<Gate>,
}

impl Wired<Site> for Gate {
    type StartedBy = Outside;
    fn on_effect(&self, _id: &u32, _out: &mut Outbox<Site, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Door for Site {
    type Event = u32;
    type Out = ();
    fn door(out: &mut Outbox<Site, Outside>, id: u32) {
        out.spawn::<Gate>(
            id,
            gate::State::Shut(gate::Shut),
            state_graph::NoShared,
            |machine| Gate { machine },
        );
    }
}

#[test]
fn a_machine_starts_from_an_outside_event() {
    let mut program = Program::<Site>::new();
    let report = program.send(7);
    assert_eq!(report.added::<Gate>(), [7]);
    let state = match program.app().gates.get(&7) {
        Some(gate) => gate.machine().get().state(),
        None => panic!("no gate 7"),
    };
    assert_eq!(state, &gate::State::Shut(gate::Shut));
}
