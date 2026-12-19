//! The two limits: repeats of one message, and machines started in one round.

use state_graph::NoShared;
use state_graph_wiring::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LatchId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BossId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct WorkerId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NestId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EggId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SinkId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CounterId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RingId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct AId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BId(u32);

mod latch {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Flipped;
    state_graph::machine! {
        name: Latch;
        refusals: "limits.latch";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Poke }
        reactions { flipped -> Flipped; }
        start: Off;
        final: [];
        transitions { Off + Poke => On; On + Poke => Off; }
    }
    fn flipped(_: &Change<'_>) -> Vec<Flipped> {
        vec![Flipped]
    }
}

mod sink {
    state_graph::machine! {
        name: Sink;
        refusals: "limits.sink";
        derive: Debug, Clone, PartialEq;
        states { Idle, Shut }
        inputs { Note, Close }
        start: Idle;
        final: [Shut];
        transitions {
            Idle + Note => unchanged("nothing to do");
            Idle + Close => Shut;
            Shut + [Note, Close] => unchanged("shut");
        }
    }
}

mod boss {
    state_graph::machine! {
        name: Boss;
        refusals: "limits.boss";
        derive: Debug, Clone, PartialEq;
        states { Open, Closed }
        inputs { Tell, End }
        reactions { ended -> Ended; }
        start: Open;
        final: [Closed];
        transitions {
            Open + Tell => Open;
            Open + End => Closed;
            Closed + [Tell, End] => unchanged("closed");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Ended;
    fn ended(change: &Change<'_>) -> Vec<Ended> {
        match change.new {
            State::Closed(_) => vec![Ended],
            State::Open(_) => vec![],
        }
    }
}

mod worker {
    state_graph::machine! {
        name: Worker;
        refusals: "limits.worker";
        derive: Debug, Clone, PartialEq;
        states { Running, Over }
        inputs { Stop }
        reactions { over -> WorkerOver; }
        start: Running;
        final: [Over];
        transitions {
            Running + Stop => Over;
            Over + Stop => unchanged("over");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct WorkerOver;
    fn over(change: &Change<'_>) -> Vec<WorkerOver> {
        match change.new {
            State::Over(_) => vec![WorkerOver],
            State::Running(_) => vec![],
        }
    }
}

mod nest {
    state_graph::machine! {
        name: Nest;
        refusals: "limits.nest";
        derive: Debug, Clone, PartialEq;
        states { Open, Shut }
        inputs { Hatch { next: u32 }, Close }
        reactions { hatched -> Hatched; }
        start: Open;
        final: [Shut];
        transitions {
            Open + Hatch => Open;
            Open + Close => Shut;
            Shut + [Hatch, Close] => unchanged("shut");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Hatched(pub u32);
    fn hatched(change: &Change<'_>) -> Vec<Hatched> {
        match change.event {
            Input::Hatch(hatch) => vec![Hatched(hatch.next)],
            Input::Close(_) => vec![],
        }
    }
}

mod egg {
    state_graph::machine! {
        name: Egg;
        refusals: "limits.egg";
        derive: Debug, Clone, PartialEq;
        states { Whole, Cracked }
        inputs { Crack }
        reactions { cracked -> EggCracked; }
        start: Whole;
        final: [Cracked];
        transitions {
            Whole + Crack => Cracked;
            Cracked + Crack => unchanged("cracked");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct EggCracked;
    fn cracked(change: &Change<'_>) -> Vec<EggCracked> {
        match change.new {
            State::Cracked(_) => vec![EggCracked],
            State::Whole(_) => vec![],
        }
    }
}

mod counter {
    state_graph::machine! {
        name: Counter;
        refusals: "limits.counter";
        derive: Debug, Clone, PartialEq;
        states { Live, Stopped }
        inputs { Count { n: u32 }, Stop }
        reactions { next -> Next; }
        start: Live;
        final: [Stopped];
        transitions {
            Live + Count => Live;
            Live + Stop => Stopped;
            Stopped + [Count, Stop] => unchanged("stopped");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Next(pub u32);
    fn next(change: &Change<'_>) -> Vec<Next> {
        match change.event {
            Input::Count(count) => vec![Next(count.n + 1)],
            Input::Stop(_) => vec![],
        }
    }
}

// Two machine types that start each other, and a ring that tells every ring machine.
mod a_side {
    state_graph::machine! {
        name: ASide;
        refusals: "limits.a";
        derive: Debug, Clone, PartialEq;
        states { Idle, Done }
        inputs { Go }
        reactions { done -> Finished; }
        start: Idle;
        final: [Done];
        transitions { Idle + Go => Done; Done + Go => unchanged("done"); }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Finished;
    fn done(change: &Change<'_>) -> Vec<Finished> {
        match change.new {
            State::Done(_) => vec![Finished],
            State::Idle(_) => vec![],
        }
    }
}

mod ring {
    state_graph::machine! {
        name: Ring;
        refusals: "limits.ring";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Poke }
        reactions { flipped -> Flipped; }
        start: Off;
        final: [];
        transitions { Off + Poke => On; On + Poke => Off; }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Flipped;
    fn flipped(_: &Change<'_>) -> Vec<Flipped> {
        vec![Flipped]
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = LatchId)]
struct Latch {
    machine: Locked<latch::Latch>,
    other: LatchId,
    notes: u32,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = SinkId)]
struct Sink {
    machine: Locked<sink::Sink>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = BossId)]
struct Boss {
    machine: Locked<boss::Boss>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = WorkerId)]
struct Worker {
    machine: Locked<worker::Worker>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = NestId)]
struct Nest {
    machine: Locked<nest::Nest>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = EggId)]
struct Egg {
    machine: Locked<egg::Egg>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = CounterId)]
struct Counter {
    machine: Locked<counter::Counter>,
    other: CounterId,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = RingId)]
struct Ring {
    machine: Locked<ring::Ring>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = AId)]
struct Aa {
    machine: Locked<a_side::ASide>,
}
#[derive(Clone, HoldsMachine)]
#[machine(id = BId)]
struct Bb {
    machine: Locked<a_side::ASide>,
}

#[derive(Default, Clone, Wiring)]
struct Limits {
    latches: Machines<Latch>,
    sinks: Machines<Sink>,
    bosses: Machines<Boss>,
    workers: Machines<Worker>,
    nests: Machines<Nest>,
    eggs: Machines<Egg>,
    counters: Machines<Counter>,
    rings: Machines<Ring>,
    aas: Machines<Aa>,
    bbs: Machines<Bb>,
}

impl Wired<Limits> for Latch {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &LatchId, out: &mut Outbox<Limits, Self>, _: latch::Effect) {
        out.send_to::<Latch>(
            self.other,
            latch::Input::Poke(latch::Poke),
            Gone::Ignore("no such latch"),
        );
        // each note goes to its own sink, so the notes never repeat a key before the pokes do
        for sink in 1..=self.notes {
            out.send_to::<Sink>(
                SinkId(sink),
                sink::Input::Note(sink::Note),
                Gone::Ignore("no sink"),
            );
        }
    }
}
impl Wired<Limits> for Sink {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &SinkId, _: &mut Outbox<Limits, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}
impl Wired<Limits> for Boss {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &BossId, out: &mut Outbox<Limits, Self>, _: boss::Effect) {
        out.send::<Every<Worker>>(worker::Input::Stop(worker::Stop));
    }
}
impl Wired<Limits> for Worker {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &WorkerId, out: &mut Outbox<Limits, Self>, _: worker::Effect) {
        out.send_to::<Boss>(
            BossId(1),
            boss::Input::Tell(boss::Tell),
            Gone::Ignore("no boss"),
        );
    }
}
impl Wired<Limits> for Nest {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &NestId, out: &mut Outbox<Limits, Self>, effect: nest::Effect) {
        match effect {
            nest::Effect::Hatched(hatched) => {
                let id = EggId(hatched.0);
                out.spawn::<Egg>(id, egg::State::Whole(egg::Whole), NoShared, |machine| Egg {
                    machine,
                });
                out.send_to::<Egg>(id, egg::Input::Crack(egg::Crack), Gone::Ignore("no egg"));
            }
        }
    }
}
impl Wired<Limits> for Egg {
    type Needs = Unique<Nest>;
    fn lives_while(&self, _: &Nest) -> bool {
        true
    }

    type StartedBy = Nest;
    fn on_effect(&self, id: &EggId, out: &mut Outbox<Limits, Self>, _: egg::Effect) {
        out.send_to::<Nest>(
            NestId(1),
            nest::Input::Hatch(nest::Hatch { next: id.0 + 1 }),
            Gone::Ignore("no nest"),
        );
    }
}
impl Wired<Limits> for Counter {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &CounterId, out: &mut Outbox<Limits, Self>, effect: counter::Effect) {
        match effect {
            counter::Effect::Next(next) => out.send_to::<Counter>(
                self.other,
                counter::Input::Count(counter::Count { n: next.0 }),
                Gone::Ignore("no counter"),
            ),
        }
    }
}
impl Wired<Limits> for Ring {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &RingId, out: &mut Outbox<Limits, Self>, _: ring::Effect) {
        out.send::<Every<Ring>>(ring::Input::Poke(ring::Poke));
    }
}
// Each side starts the other with the next id and tells it to go, so no key ever repeats.
impl Wired<Limits> for Aa {
    // each starts the other, so neither can need the other: they would go in a circle
    const MAY_OUTLIVE: Option<&'static str> = Some("a and b start each other");
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Bb;
    fn on_effect(&self, id: &AId, out: &mut Outbox<Limits, Self>, _: a_side::Effect) {
        let next = BId(id.0 + 1);
        out.spawn::<Bb>(
            next,
            a_side::State::Idle(a_side::Idle),
            NoShared,
            |machine| Bb { machine },
        );
        out.send_to::<Bb>(next, a_side::Input::Go(a_side::Go), Gone::Ignore("no b"));
    }
}
impl Wired<Limits> for Bb {
    const MAY_OUTLIVE: Option<&'static str> = Some("a and b start each other");
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Aa;
    fn on_effect(&self, id: &BId, out: &mut Outbox<Limits, Self>, _: a_side::Effect) {
        let next = AId(id.0 + 1);
        out.spawn::<Aa>(
            next,
            a_side::State::Idle(a_side::Idle),
            NoShared,
            |machine| Aa { machine },
        );
        out.send_to::<Aa>(next, a_side::Input::Go(a_side::Go), Gone::Ignore("no a"));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Poke(LatchId),
    Tell,
    End,
    Batch(Vec<Event>),
    Hatch,
    Count(CounterId),
    PokeRing,
    GoA(AId),
    NoteAll,
    RestoreNestWithEggs(u32),
}

impl Door for Limits {
    type Facts = ();
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<Limits, Outside>, event: Event) {
        match event {
            Event::Poke(id) => out.send_to::<Latch>(
                id,
                latch::Input::Poke(latch::Poke),
                Gone::Ignore("no such latch"),
            ),
            Event::Tell => out.send_to::<Boss>(
                BossId(1),
                boss::Input::Tell(boss::Tell),
                Gone::Ignore("no boss"),
            ),
            Event::End => out.send_to::<Boss>(
                BossId(1),
                boss::Input::End(boss::End),
                Gone::Ignore("no boss"),
            ),
            Event::Batch(events) => {
                for event in events {
                    Limits::door(out, event);
                }
            }
            Event::Hatch => {
                out.spawn::<Nest>(
                    NestId(1),
                    nest::State::Open(nest::Open),
                    NoShared,
                    |machine| Nest { machine },
                );
                out.send_to::<Nest>(
                    NestId(1),
                    nest::Input::Hatch(nest::Hatch { next: 1 }),
                    Gone::Ignore("no nest"),
                );
            }
            Event::Count(id) => out.send_to::<Counter>(
                id,
                counter::Input::Count(counter::Count { n: 0 }),
                Gone::Ignore("no counter"),
            ),
            Event::GoA(id) => {
                out.send_to::<Aa>(id, a_side::Input::Go(a_side::Go), Gone::Ignore("no a"))
            }
            Event::RestoreNestWithEggs(count) => {
                out.restore::<Nest>(
                    NestId(1),
                    Nest {
                        machine: Locked::at(nest::State::Open(nest::Open), NoShared),
                    },
                );
                for id in 1..=count {
                    out.restore::<Egg>(
                        EggId(id),
                        Egg {
                            machine: Locked::at(egg::State::Whole(egg::Whole), NoShared),
                        },
                    );
                }
            }
            Event::NoteAll => out.send::<Every<Sink>>(sink::Input::Note(sink::Note)),
            Event::PokeRing => out.send::<Every<Ring>>(ring::Input::Poke(ring::Poke)),
        }
    }
}

fn latches(notes: u32) -> Program<Limits> {
    let (program, _) = Program::<Limits>::restored(&(), |out| {
        for (id, other) in [(1, 2), (2, 1)] {
            out.restore::<Latch>(
                LatchId(id),
                Latch {
                    machine: Locked::at(latch::State::Off(latch::Off), NoShared),
                    other: LatchId(other),
                    notes,
                },
            );
        }
        for id in 1..=3 {
            out.restore::<Sink>(
                SinkId(id),
                Sink {
                    machine: Locked::at(sink::State::Idle(sink::Idle), NoShared),
                },
            );
        }
    });
    program
}

fn workers(count: u32) -> Program<Limits> {
    let (program, _) = Program::<Limits>::restored(&(), |out| {
        out.restore::<Boss>(
            BossId(1),
            Boss {
                machine: Locked::at(boss::State::Open(boss::Open), NoShared),
            },
        );
        for id in 1..=count {
            out.restore::<Worker>(
                WorkerId(id),
                Worker {
                    machine: Locked::at(worker::State::Running(worker::Running), NoShared),
                },
            );
        }
    });
    program
}

fn all_workers_over(program: &Program<Limits>) -> bool {
    program
        .app()
        .workers
        .iter()
        .all(|(_, worker)| worker.machine().get().state() == &worker::State::Over(worker::Over))
}

#[test]
fn a_message_loop_stops_at_the_repeat_limit() {
    let mut program = latches(0);
    let report = program.send(&(), Event::Poke(LatchId(1)));
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_repeats: Latch LatchId(2) got Poke 1000 times from Latch LatchId(1)")
    );
    assert_eq!(report.dropped, 0);
    assert_eq!(report.moved::<Latch>().len(), 2001);
    // both latches are in a real state, and the program still answers
    assert_eq!(program.app().latches.len(), 2);

    let mut program = latches(3);
    let report = program.send(&(), Event::Poke(LatchId(1)));
    assert!(report.stopped.is_some());
    assert_eq!(report.dropped, 3);
}

#[test]
fn fifteen_hundred_calls_that_each_tell_the_boss_once_do_not_stop() {
    for count in [900, 1_500, 10_000] {
        let mut program = workers(count);
        let report = program.send(&(), Event::End);
        assert!(report.stopped.is_none(), "{count}: {:?}", report.stopped);
        assert!(all_workers_over(&program));
        assert_eq!(report.dropped, 0);
    }
}

#[test]
fn a_thousand_open_calls_end_without_stopping() {
    let mut program = workers(1_000);
    let report = program.send(&(), Event::End);
    assert!(report.stopped.is_none());
    assert!(report.steps >= 1_002, "{}", report.steps);
    assert!(report.steps <= 2_100, "{}", report.steps);
}

#[test]
fn endless_new_machines_stop_at_the_spawn_limit() {
    let mut program = Program::<Limits>::new();
    program.cap_spawns(50);
    let report = program.send(&(), Event::Hatch);
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_spawns: Egg was started 50 times")
    );
    assert_eq!(report.added::<Egg>().len(), 50);
    assert_eq!(program.app().eggs.len(), 50);
    assert_eq!(report.dropped, 1);
    let nest = program.app().nests.get(&NestId(1));
    assert!(nest.is_some_and(|nest| nest.machine().get().state() == &nest::State::Open(nest::Open)));
}

#[test]
fn with_the_default_limits_the_spawn_limit_fires_not_the_repeat_limit() {
    let mut program = Program::<Limits>::new();
    let report = program.send(&(), Event::Hatch);
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_spawns: Egg was started 10000 times")
    );
    assert_eq!(report.added::<Egg>().len(), 10_000);
}

#[test]
fn a_stop_inside_send_all_hands_back_the_rest() {
    let mut program = latches(0);
    let events = vec![
        Event::Tell,
        Event::Poke(LatchId(1)),
        Event::Tell,
        Event::End,
        Event::Tell,
    ];
    let report = program.send_all(&(), events.clone());
    assert!(report.stopped.is_some());
    assert_eq!(report.not_run, [Event::Tell, Event::End, Event::Tell]);
    // the event that stopped is the one just before the first of `not_run`
    assert_eq!(
        events[events.len() - report.not_run.len() - 1],
        Event::Poke(LatchId(1))
    );
    // the event whose round stopped is not handed back, and what ran before it is reported
    assert!(!report.moved::<Latch>().is_empty());
    let rest = report.not_run;
    let again = program.send_all(&(), rest);
    assert!(again.stopped.is_none());
    assert!(again.not_run.is_empty());
    assert_eq!(again.steps, 3);
}

#[test]
fn after_a_stop_the_next_send_starts_clean() {
    let mut program = latches(0);
    let first = program.send(&(), Event::Poke(LatchId(1)));
    assert!(first.stopped.is_some());
    let quiet = program.send(&(), Event::Tell);
    assert!(quiet.stopped.is_none());
    assert_eq!(quiet.dropped, 0);
    // a count left over from the first loop would stop the second one earlier
    let second = program.send(&(), Event::Poke(LatchId(1)));
    assert_eq!(second.steps, first.steps);
    assert_eq!(second.stopped, first.stopped);
}

#[test]
fn a_loop_whose_input_carries_a_growing_number_stops() {
    let (mut program, _) = Program::<Limits>::restored(&(), |out| {
        for (id, other) in [(1, 2), (2, 1)] {
            out.restore::<Counter>(
                CounterId(id),
                Counter {
                    machine: Locked::at(counter::State::Live(counter::Live), NoShared),
                    other: CounterId(other),
                },
            );
        }
    });
    let report = program.send(&(), Event::Count(CounterId(1)));
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_repeats: Counter CounterId(2) got Count 1000 times from Counter CounterId(1)")
    );
}

#[test]
fn door_events_are_not_counted_against_the_repeat_limit() {
    let mut program = workers(0);
    let report = program.send(&(), Event::Batch(vec![Event::Tell; 1_500]));
    assert!(report.stopped.is_none());
    assert_eq!(report.steps, 1_500);
}

#[test]
fn the_repeat_limit_is_a_setting() {
    let mut program = latches(0);
    program.cap_repeats(5);
    let report = program.send(&(), Event::Poke(LatchId(1)));
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_repeats: Latch LatchId(2) got Poke 5 times from Latch LatchId(1)")
    );
}

#[test]
fn a_clone_keeps_the_settings() {
    let mut program = latches(0);
    program.cap_repeats(5);
    let mut copy = program.clone();
    let report = copy.send(&(), Event::Poke(LatchId(1)));
    assert!(report.stopped.is_some_and(|text| text.contains("5 times")));
}

#[test]
fn the_report_shows_a_stop() {
    let mut program = latches(2);
    let report = program.send_all(&(), [Event::Poke(LatchId(1)), Event::Tell]);
    let text = format!("{report:?}");
    for word in ["stopped", "dropped", "not_run", "cap_repeats"] {
        assert!(text.contains(word), "{word} missing from {text}");
    }
    let quiet = latches(0).send(&(), Event::Tell);
    let text = format!("{quiet:?}");
    assert!(
        !text.contains("stopped") && !text.contains("dropped"),
        "{text}"
    );
}

#[test]
fn a_restore_does_not_count_toward_the_spawn_limit() {
    let mut program = Program::<Limits>::new();
    program.cap_spawns(1);
    // five restores in a program that stops after one start
    let report = program.send(&(), Event::RestoreNestWithEggs(5));
    assert!(report.stopped.is_none());
    assert_eq!(report.restored::<Egg>().len(), 5);
    assert_eq!(program.app().eggs.len(), 5);
    // the same cap does stop starts
    let report = program.send(&(), Event::Batch(vec![Event::Hatch]));
    assert!(report.stopped.is_some());
}

#[test]
fn a_loop_through_every_among_several_machines_stops() {
    let (mut program, _) = Program::<Limits>::restored(&(), |out| {
        for id in 1..=3 {
            out.restore::<Ring>(
                RingId(id),
                Ring {
                    machine: Locked::at(ring::State::Off(ring::Off), NoShared),
                },
            );
        }
    });
    program.cap_repeats(20);
    let report = program.send(&(), Event::PokeRing);
    assert!(report
        .stopped
        .is_some_and(|text| text.starts_with("cap_repeats: Ring")));
}

#[test]
fn types_that_start_each_other_in_turn_stop_at_the_spawn_limit() {
    let (mut program, _) = Program::<Limits>::restored(&(), |out| {
        out.restore::<Aa>(
            AId(1),
            Aa {
                machine: Locked::at(a_side::State::Idle(a_side::Idle), NoShared),
            },
        );
    });
    program.cap_spawns(20);
    let report = program.send(&(), Event::GoA(AId(1)));
    assert_eq!(
        report.stopped.as_deref(),
        Some("cap_spawns: Bb was started 20 times")
    );
    assert_eq!(report.added::<Bb>().len(), 20);
    assert_eq!(report.added::<Aa>().len(), 20);
}

fn crowd(count: u32) -> Program<Limits> {
    let (program, _) = Program::<Limits>::restored(&(), |out| {
        for id in 1..=count {
            out.restore::<Ring>(
                RingId(id),
                Ring {
                    machine: Locked::at(ring::State::Off(ring::Off), NoShared),
                },
            );
        }
    });
    program
}

#[test]
fn a_crowd_that_tells_itself_stops_at_the_step_limit() {
    for count in [100, 1_000] {
        let mut program = crowd(count);
        let start = std::time::Instant::now();
        let report = program.send(&(), Event::PokeRing);
        let took = start.elapsed();
        let why = report.stopped.as_deref().unwrap_or("not stopped");
        println!(
            "crowd {count}: {took:?}, steps {}, dropped {}, {why}",
            report.steps, report.dropped
        );
        assert!(
            why.starts_with("cap_steps: one event caused 1000000 steps; the last was Ring RingId("),
            "{why}"
        );
        assert!(why.contains(" sending Poke to "), "{why}");
        assert!(
            report.steps <= 1_000_001 + count as usize,
            "{}",
            report.steps
        );
    }
}

#[test]
fn a_small_crowd_still_stops_at_the_repeat_limit() {
    // three machines reach 1,000 of one key long before a million steps
    let mut program = crowd(3);
    let report = program.send(&(), Event::PokeRing);
    let why = report.stopped.as_deref().unwrap_or("not stopped");
    assert!(why.starts_with("cap_repeats: Ring"), "{why}");
}

#[test]
fn a_door_message_to_every_machine_does_not_count_toward_the_step_limit() {
    let (mut program, _) = Program::<Limits>::restored(&(), |out| {
        for id in 1..=1_500 {
            out.restore::<Sink>(
                SinkId(id),
                Sink {
                    machine: Locked::at(sink::State::Idle(sink::Idle), NoShared),
                },
            );
        }
    });
    program.cap_steps(1_000);
    let report = program.send(&(), Event::NoteAll);
    assert!(report.stopped.is_none(), "{:?}", report.stopped);
    assert_eq!(report.steps, 1_501);
}

#[test]
fn the_step_limit_is_a_setting_and_names_a_send_not_yet_turned_into_messages() {
    let mut program = crowd(3);
    program.cap_steps(4);
    program.cap_repeats(1_000_000);
    let report = program.send(&(), Event::PokeRing);
    let why = report.stopped.as_deref().unwrap_or("not stopped");
    assert!(
        why.starts_with("cap_steps: one event caused 4 steps; the last was Ring RingId("),
        "{why}"
    );
    assert!(report.dropped <= 4);
}

#[test]
fn a_handler_that_adds_many_items_names_the_first_one_over_the_limit() {
    // with a limit of zero the first item a handler adds is refused, and the rest are not looked at
    let mut program = latches(2);
    program.cap_steps(0);
    let report = program.send(&(), Event::Poke(LatchId(1)));
    let why = report.stopped.as_deref().unwrap_or("not stopped");
    assert!(
        why.contains("Latch LatchId(1) sending Poke to Latch LatchId(2)"),
        "{why}"
    );
}
