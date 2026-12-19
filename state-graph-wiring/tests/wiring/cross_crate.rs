//! A machine and its struct come from another crate; the app and its wiring are written here.
use state_graph_wiring::*;
use wiring_fixture::{gate, Gate};

#[derive(Default, Wiring)]
struct Site {
    gates: Machines<Gate>,
}

impl Wired<Site> for Gate {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, id: &u32, out: &mut Outbox<Site, Self>, effect: gate::Effect) {
        match effect {
            gate::Effect::Opened(_) => {
                out.emit(*id);
                out.send::<Every<Gate>>(gate::Input::Push(gate::Push));
                out.send_to::<Gate>(
                    99,
                    gate::Input::Push(gate::Push),
                    Gone::Ignore("no gate 99"),
                );
            }
        }
    }
}

enum Event {
    Spawn(u32),
    Push(u32),
    Label(u32, &'static str),
}

impl Door for Site {
    type Facts = ();
    type Event = Event;
    type Out = u32;
    fn door(out: &mut Outbox<Site, Outside>, event: Event) {
        match event {
            Event::Spawn(id) => out.spawn::<Gate>(
                id,
                gate::State::Shut(gate::Shut),
                state_graph::NoShared,
                |machine| Gate {
                    machine,
                    label: String::new(),
                },
            ),
            Event::Push(id) => out.send_to::<Gate>(
                id,
                gate::Input::Push(gate::Push),
                Gone::Ignore("no such gate"),
            ),
            Event::Label(id, label) => {
                out.edit::<Gate>(id, Gone::Ignore("no such gate"), move |gate| {
                    gate.label = label.into()
                })
            }
        }
    }
}

fn gate_state(program: &Program<Site>, id: u32) -> &gate::State {
    match program.app().gates.get(&id) {
        Some(gate) => gate.machine().get().state(),
        None => panic!("no gate {id}"),
    }
}

#[test]
fn a_machine_starts_from_an_outside_event() {
    let mut program = Program::<Site>::new();
    let report = program.send(&(), Event::Spawn(7));
    assert_eq!(report.added::<Gate>(), [7]);
    assert_eq!(gate_state(&program, 7), &gate::State::Shut(gate::Shut));
}

#[test]
fn send_send_to_edit_and_emit_work_on_a_struct_from_another_crate() {
    let mut program = Program::<Site>::new();
    let _ = program.send(&(), Event::Spawn(1));
    let _ = program.send(&(), Event::Spawn(2));
    let report = program.send(&(), Event::Push(1));
    // gate 1 opens, tells every gate to open (gate 2 does), and each opening says its id
    assert_eq!(report.out, [1, 2]);
    assert_eq!(report.moved::<Gate>(), [1, 2]);
    assert_eq!(
        report.ignored::<Gate>(),
        [(Some(99), "no gate 99"), (Some(99), "no gate 99")]
    );
    assert_eq!(gate_state(&program, 2), &gate::State::Open(gate::Open));

    let report = program.send(&(), Event::Label(2, "north"));
    assert_eq!(report.edited::<Gate>(), [2]);
    let label = program.app().gates.get(&2).map(|gate| gate.label.clone());
    assert_eq!(label.as_deref(), Some("north"));
    assert_eq!(gate_state(&program, 2), &gate::State::Open(gate::Open));
}
