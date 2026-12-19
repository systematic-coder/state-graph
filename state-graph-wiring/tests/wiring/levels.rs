//! The order of work between levels: what a message causes runs after everything that is
//! already waiting. Three kinds of machine, two of each, all recorded with `emit`.

use state_graph::NoShared;
use state_graph_wiring::*;

mod toggle {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Fired;

    state_graph::machine! {
        name: Toggle;
        refusals: "wiring.toggle";
        derive: Debug, Clone, PartialEq;

        states { Off, On }
        inputs { Poke }
        reactions { fired -> Fired; }

        start: Off;
        final: [];

        transitions {
            Off + Poke => On;
            On + Poke => Off;
        }
    }

    fn fired(_: &Change<'_>) -> Vec<Fired> {
        vec![Fired]
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Door,
    A(u32),
    B(u32),
    C(u32),
}

#[derive(HoldsMachine)]
#[machine(id = u32)]
struct A {
    machine: Locked<toggle::Toggle>,
}
#[derive(HoldsMachine)]
#[machine(id = u32)]
struct B {
    machine: Locked<toggle::Toggle>,
}
#[derive(HoldsMachine)]
#[machine(id = u32)]
struct C {
    machine: Locked<toggle::Toggle>,
}

#[derive(Default, Wiring)]
struct Levels {
    a: Machines<A>,
    b: Machines<B>,
    c: Machines<C>,
}

fn poke() -> toggle::Input {
    toggle::Input::Poke(toggle::Poke)
}

impl Wired<Levels> for A {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, id: &u32, out: &mut Outbox<Levels, Self>, _: toggle::Effect) {
        out.emit(Seen::A(*id));
        out.send::<Every<B>>(poke());
        out.send_to::<C>(1, poke(), Gone::Ignore("no such C"));
    }
}

impl Wired<Levels> for B {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, id: &u32, out: &mut Outbox<Levels, Self>, _: toggle::Effect) {
        out.emit(Seen::B(*id));
        out.send::<Every<C>>(poke());
    }
}

impl Wired<Levels> for C {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, id: &u32, out: &mut Outbox<Levels, Self>, _: toggle::Effect) {
        out.emit(Seen::C(*id));
    }
}

impl Door for Levels {
    type Facts = ();
    type Event = ();
    type Out = Seen;
    fn door(out: &mut Outbox<Levels, Outside>, (): ()) {
        out.emit(Seen::Door);
        out.send::<Every<A>>(poke());
    }
}

fn program() -> Program<Levels> {
    let (program, _) = Program::<Levels>::restored(&(), |out| {
        for id in [1, 2] {
            let off = || toggle::State::Off(toggle::Off);
            out.restore::<A>(
                id,
                A {
                    machine: Locked::at(off(), NoShared),
                },
            );
            out.restore::<B>(
                id,
                B {
                    machine: Locked::at(off(), NoShared),
                },
            );
            out.restore::<C>(
                id,
                C {
                    machine: Locked::at(off(), NoShared),
                },
            );
        }
    });
    program
}

#[test]
fn what_a_message_causes_runs_after_everything_already_waiting() {
    let report = program().send(&(), ());
    // The queue is first in, first out. A1 and A2 run first, each queueing a send to every B
    // and a message to C1. Those sends run next: B1 and B2 queue a send to every C behind
    // everything that is still waiting, including A2's follow-ups. Written out, the queue
    // after each step:
    //   door: [send A]                       -> A1, A2 first
    //   A1: [A2, sendB, C1]   A2: [sendB, C1, sendB, C1]
    //   sendB: [B1, B2, C1, sendB, C1]       B1 and B2 each queue a send to every C
    //   B1, B2: [C1, sendB, C1, sendC, sendC]
    //   C1; then the second sendB: [B1, B2, C1, sendC x4]
    //   B1, B2 again; C1; then four sends to every C, each C1 and C2.
    let expected = [
        Seen::Door,
        Seen::A(1),
        Seen::A(2),
        Seen::B(1),
        Seen::B(2),
        Seen::C(1),
        Seen::B(1),
        Seen::B(2),
        Seen::C(1),
        Seen::C(1),
        Seen::C(2),
        Seen::C(1),
        Seen::C(2),
        Seen::C(1),
        Seen::C(2),
        Seen::C(1),
        Seen::C(2),
    ];
    assert_eq!(report.out, expected);
}
