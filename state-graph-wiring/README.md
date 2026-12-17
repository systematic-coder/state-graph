# state-graph-wiring

Connects several `machine!` machines (see `state-graph`) in one program. You write
one struct for each machine, one struct for the app that lists them, and one
function that takes events from outside. The program owns the app, runs it and
tells you what changed.

## Example

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

state_graph::machine! {
    name: Session;
    refusals: "app.session";
    derive: Debug, Clone, PartialEq;

    states { Open, Closed }
    inputs { Close }

    start: Open;
    final: [Closed];

    transitions {
        Open + Close => Closed;
        Closed + Close => unchanged("already closed");
    }
}

// Each machine says which id it is known by, so the ids of two machines cannot be mixed up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SessionId(u32);

// The machine and the data beside it live in one struct.
#[derive(HoldsMachine)]
#[machine(id = SessionId)]
struct Held {
    machine: Locked<Session>,
}

// The app lists its machines. `Machines<Held>` is what makes `Held` exist.
#[derive(Default, Wiring)]
struct App {
    sessions: Machines<Held>,
}

impl Wired<App> for Held {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside; // an event from outside creates it
    fn on_effect(&self, _id: &SessionId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

// The one way events enter the app.
impl Door for App {
    type Event = SessionId;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, id: SessionId) {
        out.spawn::<Held>(id, State::Open(Open), NoShared, |machine| Held { machine });
    }
}

let mut program = Program::<App>::new();
let report = program.send(SessionId(1));
assert_eq!(report.added::<Held>(), [SessionId(1)]);
let held = program.app().sessions.get(&SessionId(1));
assert!(held.is_some_and(|held| held.machine().get().state() == &State::Open(Open)));
```

## What a person writes

- `#[derive(HoldsMachine)]` with `#[machine(id = SomeId)]` on each struct that holds a
  machine. The struct has exactly one `Locked<M>` field, written with the plain name
  `Locked<..>` (a type alias for it is not recognised) and no type parameters. There is
  no default id type: two machines that silently shared one could have their ids mixed
  up. An id type must be `Ord + Clone + Debug + Send + Sync + 'static`. The machine needs
  `derive: Debug, Clone, PartialEq`, and its shared data, if any, `PartialEq`.
- `#[derive(Wiring)]` on the app struct, together with `#[derive(Default)]`: `Program::new`
  starts from `Default`. Its fields are `Machines<T>`.
- Only the derives implement `HoldsMachine` and `Wiring`. A handwritten impl is not
  supported: the program relies on the machine accessors reaching one `Locked`, and on the
  plan listing every `Machines<T>` field, and Rust cannot check either for a handwritten impl.
- `impl Wired<App>` for each machine struct: `StartedBy` (`Outside`, or the machine
  type whose effect starts it), `Needs` and `lives_while` (see "What keeps a machine alive"),
  and `on_effect`, which gets the machine's id, an outbox and the effect. `on_end` has a
  default that does nothing.
- `impl Door for App`: `Event` is what enters the app, and `door` turns it into starts and
  restores, messages and edits. `Out` is the type of `Report::out`, the list of what the app
  hands back.

## Starting and restoring machines

- `out.spawn::<T>(id, state, shared, make)` starts a machine. The state must be the
  machine's start state, and the id must be free: otherwise the start is refused and
  the report says `wrong_start_state` or `duplicate`. `make` builds the struct around
  the `Locked` it is given; the program keeps its own `Locked`, so a machine built
  somewhere else cannot be slipped in.
- `Program::restored(|out| ..)` builds a program from saved machines, in any state,
  with `out.restore::<T>(id, value)`. It skips the start rules, runs no effect for a
  restored machine, and lists it in `report.restored::<T>()` and `report.added::<T>()`.
  `restore` also works from a normal door event.
- `Locked::at(state, shared)` builds a machine in any state, for tests of plain
  functions. A `Locked` can be read (`get`) and never stepped by outside code.

## One machine tells another

An effect of one machine becomes an input of another through the outbox that `on_effect`
gets. Here closing an order cancels every parcel:

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod order {
    state_graph::machine! {
        name: Order;
        refusals: "app.order";
        derive: Debug, Clone, PartialEq;

        states { Open, Closed }
        inputs { Close }
        reactions { closed -> OrderClosed; }

        start: Open;
        final: [Closed];

        transitions {
            Open + Close => Closed;
            Closed + Close => unchanged("already closed");
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct OrderClosed;

    fn closed(change: &Change<'_>) -> Vec<OrderClosed> {
        match change.new {
            State::Closed(_) => vec![OrderClosed],
            State::Open(_) => vec![],
        }
    }
}

mod parcel {
    state_graph::machine! {
        name: Parcel;
        refusals: "app.parcel";
        derive: Debug, Clone, PartialEq;

        states { Packed, Cancelled }
        inputs { Cancel }

        start: Packed;
        final: [Cancelled];

        transitions {
            Packed + Cancel => Cancelled;
            Cancelled + Cancel => unchanged("already cancelled");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OrderId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ParcelId(u32);

#[derive(HoldsMachine)]
#[machine(id = OrderId)]
struct Order {
    machine: Locked<order::Order>,
    note: String, // data beside the machine; only an `edit` at the door changes it
}

#[derive(HoldsMachine)]
#[machine(id = ParcelId)]
struct Parcel {
    machine: Locked<parcel::Parcel>,
}

#[derive(Default, Wiring)]
struct App {
    orders: Machines<Order>,
    parcels: Machines<Parcel>,
}

impl Wired<App> for Order {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _id: &OrderId, out: &mut Outbox<App, Self>, effect: order::Effect) {
        match effect {
            // every parcel, whoever started it, and also one whose start is still waiting
            order::Effect::OrderClosed(_) => {
                out.send::<Every<Parcel>>(parcel::Input::Cancel(parcel::Cancel))
            }
        }
    }
}

impl Wired<App> for Parcel {
    type Needs = state_graph_wiring::Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _id: &ParcelId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

enum Event {
    Open(OrderId),
    Pack(ParcelId),
    Close(OrderId),
    Note(OrderId, String),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Open(id) => {
                out.spawn::<Order>(id, order::State::Open(order::Open), NoShared, |machine| Order { machine, note: String::new() })
            }
            Event::Pack(id) => {
                out.spawn::<Parcel>(id, parcel::State::Packed(parcel::Packed), NoShared, |machine| Parcel { machine })
            }
            // a message to one id says what to do when that id is not there
            Event::Close(id) => out.send_to::<Order>(
                id,
                order::Input::Close(order::Close),
                Gone::Ignore("the order was removed"),
            ),
            // data beside a machine changes only here, at the door, and never touches the machine
            Event::Note(id, note) => out.edit::<Order>(id, Gone::Ignore("the order was removed"), move |order| {
                order.note = note
            }),
        }
    }
}

let mut program = Program::<App>::new();
let _ = program.send_all([Event::Open(OrderId(1)), Event::Pack(ParcelId(1)), Event::Pack(ParcelId(2))]);
let report = program.send(Event::Close(OrderId(1)));
assert_eq!(report.moved::<Order>(), [OrderId(1)]);
assert_eq!(report.moved::<Parcel>(), [ParcelId(1), ParcelId(2)]);
let report = program.send(Event::Note(OrderId(1), "left at the door".into()));
assert_eq!(report.edited::<Order>(), [OrderId(1)]);
assert!(report.moved::<Order>().is_empty());
let order = program.app().orders.get(&OrderId(1));
assert!(order.is_some_and(|order| order.note == "left at the door"));
let parcel = program.app().parcels.get(&ParcelId(1));
assert!(parcel.is_some_and(|p| p.machine().get().state() == &parcel::State::Cancelled(parcel::Cancelled)));
```

## Sending, editing and handing out

All of these are methods of the outbox. An outbox only collects: the round runs what it
collected, in the order it was pushed, after what is already waiting.

- `out.send::<Every<T>>(input)` sends one input to every machine of type `T`. The machines
  are picked when the `send` is reached in the queue, not when it is written, so a
  machine whose start is already waiting gets the message too. The messages it turns into
  run before anything pushed after it. `Every` cannot be missing, so `send` takes no `Gone`.
  `send::<T>` with a plain type does not compile: the build says to use `Every<..>`,
  `SameId<..>`, `Unique<..>` or `send_to`.
- `out.send_to::<T>(id, input, gone)` sends to the machine whose id you hold. If it is not
  there, `gone` says what happens: `Gone::Ignore("why")` is listed in `report.ignored::<T>()`
  with the reason; `Gone::Report(&code)` is listed in `report.gone::<T>()` with the code
  itself (a value of your own type that implements `Code`), so a host acts on a value and
  never on text. There is no default.
- `out.edit::<T>(id, gone, |t| ..)` changes the data beside a machine, never the machine:
  the program puts its own machine back after the closure, so a closure cannot swap one in
  or step it. Only the door's outbox has `edit` and `restore`. A machine whose effect has
  to change data emits an output, the host answers with a new event at the door, and the
  door function edits and sends. Edited structs are listed in `report.edited::<T>()`.
- **Order.** The queue is first in, first out. What a message causes runs after everything
  that is already waiting, never in the middle of it. If two `A` machines each tell every
  `B`, the first `A` moves, then the second `A` moves, and only then do the `B` machines
  move; what the `B` machines cause comes after that. A `send::<Every<B>>` picks its
  machines when it is reached, and its messages run before anything the sender pushed
  after it.
- `out.emit(output)` hands a `Door::Out` to the outside; `report.out` has them in the
  order they were pushed. All three outboxes (the door's, `on_effect`'s and `on_end`'s) can
  send to an id and emit.
- A machine that cannot take the input says so itself: the report lists it in
  `refused::<T>()` with the machine's own code, and nothing changes. An input the machine
  answers with `unchanged` is not listed anywhere. A machine counts as moved
  (`report.moved::<T>()`) only if its state or its shared data differs afterwards.
- The effects of one move are handled in the order the machine's reactions are declared,
  each with its own outbox.
- `on_end` runs once for each machine that ends (see "What keeps a machine alive"). It has a default that does nothing.
- A machine's shared data must not hold a `Cell`, a `RefCell` or a lock. Those change
  without a step, so the change would not show in the report, and a cloned program would
  share it.
- A machine whose `Given` is not `NoGiven` cannot be wired: a step needs the facts and
  nothing can supply them. The build says so with rustc's own text.

## What keeps a machine alive

A machine lives while what it needs is there and says so. Each `Wired` impl names its needs
and answers one question:

- `type Needs`: what the machine reads. `Nothing`; `SameId<T>`, the machine of type `T` with
  the same id (both types must use the same id type); `Unique<T>`, the one machine of type
  `T` (a second one is refused with `only_one`, so the app has one at most, and `Unique<T>` in
  `send` or `send_maybe` builds only when some machine has `Unique<T>` in its `Needs`); `Every<T>`,
  all machines of type `T`; or two to four of these in a tuple.
- `fn lives_while(&self, needs) -> bool`: given what it reads, does this machine go on? A
  machine whose need is missing ends without being asked.

After the queue is empty the program sweeps. A machine is asked again only when one of its
needs changed, so ending one call among a thousand checks that call's machines and not the
thousand (`report.life_checks` counts the questions). Machines that end are removed in
order: the types that need the others go first, a type's higher id before its lower, and a
type's `on_end` runs after its removal. `report.removed::<T>()` lists them.

- A machine that is ending is already gone for everything that reads it: `Machines<T>` does
  not show it (`get`, `contains`, `iter`, `len`), so a machine that counts others ends in the
  same sweep as the last one. A round sweeps, runs what the last words sent, and sweeps
  again, until the queue is empty after a sweep.
- `lives_while` may depend only on the machine itself and on what it needs. Nothing asks it
  again because of a clock or a cell shared outside the app.
- Checks are not counted by `cap_steps`. One ending that changes something thousands of
  machines need makes thousands of checks (10,000 endings that each change something
  10,000 others need took 8.75 s), so keep `lives_while` cheap and `Every` readers few.
- `on_end(&self, id, out)` can send last messages. They are queued, run in the same round
  and count against the limits like any message, with the ending machine as the sender.
  `SameId` does not work there, because the machine is gone; use `Every`, `Unique` or
  `send_to` with the id you hold.
- Because the sweep waits for the queue, a message sent to a machine that was ended in the
  same round still reaches it. An id can be used again once its machine is removed. The new
  machine starts fresh, and a late message to that id reaches the new one: an id is not a
  ticket.
- `send` is for what a machine needs, since that cannot be missing. For anything else use
  `send_maybe::<S>(input, gone)`, which says what happens when nothing is there. A `send`
  that finds nothing (a machine started without its need, before the sweep ends it) is
  listed in `report.broken::<T>()`, never silently dropped. That list also holds a target that
  started later in the same round.
- If the needs of the app's machine types go in a circle, the build fails: the order of the
  sweep would have no start.

Here an approval lives while its call is open, so finishing the call ends the approval
without any message:

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Open, Done }
        inputs { Finish }
        start: Open;
        final: [Done];
        transitions {
            Open + Finish => Done;
            Done + Finish => unchanged("already done");
        }
    }
}

mod approval {
    state_graph::machine! {
        name: Approval;
        refusals: "app.approval";
        derive: Debug, Clone, PartialEq;
        states { Asking, Answered }
        inputs { Answer }
        start: Asking;
        final: [Answered];
        transitions {
            Asking + Answer => Answered;
            Answered + Answer => unchanged("already answered");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<call::Call>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
struct Approval {
    machine: Locked<approval::Approval>,
}

#[derive(Default, Clone, Wiring)]
struct App {
    calls: Machines<Call>,
    approvals: Machines<Approval>,
}

impl Wired<App> for Call {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Wired<App> for Approval {
    // the same id as the call it belongs to
    type Needs = SameId<Call>;
    fn lives_while(&self, call: &Call) -> bool {
        matches!(call.machine().get().state(), call::State::Open(_))
    }

    type StartedBy = Outside;
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

enum Event {
    Start(CallId),
    Finish(CallId),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Start(id) => {
                out.spawn::<Call>(id, call::State::Open(call::Open), NoShared, |machine| Call { machine });
                out.spawn::<Approval>(id, approval::State::Asking(approval::Asking), NoShared, |machine| Approval { machine });
            }
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Ignore("the call was removed"),
            ),
        }
    }
}

let mut program = Program::<App>::new();
let _ = program.send(Event::Start(CallId(1)));
assert_eq!(program.app().approvals.len(), 1);
let report = program.send(Event::Finish(CallId(1)));
// nothing was sent to the approval, and it is gone
assert!(report.moved::<Approval>().is_empty());
assert_eq!(report.removed::<Approval>(), [CallId(1)]);
assert!(program.app().approvals.is_empty());
```

## Rounds and reports

A round is one event run until nothing is left to do. `send(event)` runs one round and
`send_all(events)` runs one round per event, in turn, so the second event sees everything
the first one caused. To put several things in one round, handle them in one door call.
Each call returns one `Report` that holds the typed lists of what happened (`added::<T>()`,
`restored::<T>()`, `refused::<T>()`, `moved::<T>()`, `edited::<T>()`, `ignored::<T>()`,
`gone::<T>()`, `removed::<T>()`, `broken::<T>()`), the outputs in `out`, `steps`, the number of queue items that ran, and
`stopped`, `dropped` and `not_run` (see "When a round does not end"). A
`Program` and a `Report` can move to another thread. A program can be cloned when the app
can; stepping one copy leaves the other as it was.

## When a round does not end

Machines that answer each other can send forever, and machine types that start each other
can too. Three limits end such a round. All count from the start of the round, and all can
be set on the `Program`.

- `cap_repeats(n)`, default 1,000: how often one machine may send one kind of input to
  one machine. The key is the sender, the target machine and id, and the input's name,
  never its data, so `Count(1)`, `Count(2)`, ... is one key. Events from the door are not
  counted. A real load that sends one machine more than that many inputs of one kind from
  the same sender in one round is stopped too: raise the limit for it.
- `cap_spawns(n)`, default 10,000: how many machines of one type a round may start. Restored
  machines do not count.
- `cap_steps(n)`, default 1,000,000: how many items machines' handlers may add to the
  queue in one round: each message and start they push, and each message a
  `send` turns into. What the door pushes, and what the door's `send` turns into, does not
  count. It is counted when it is added, before any memory is taken for it, so it bounds
  time and memory.

A small loop (two machines poking each other, a start that starts itself) is stopped by
the first two limits, and their sentences name what loops. A crowd of machines that all
tell all the others reaches a million steps long before any one key reaches 1,000, so
`cap_steps` is the one a person sees there.

At a stop the call ends. The report has `stopped`, one sentence that names the limit and what
hit it (`cap_repeats: Latch LatchId(2) got Poke 1000 times from Latch LatchId(1)`, or
`cap_steps: one event caused 1000000 steps; the last was Ring RingId(1) sending Poke to every
Ring, before it was turned into messages`); `dropped`, the number of items that were waiting
in the queue and were thrown away (items a limit refused to add were never queued, so they
are not in it); and, for `send_all`, `not_run`, the events after the one that stopped, in
order. The event that stopped is not in `not_run` and its work is partly done: it is the
event just before the first one in `not_run`. A stop shows in the report's `Debug` text.
Nothing is rolled back: machines stay as the steps before the stop left them, the item that
hit the limit did not happen, and the program is usable; the next call starts with fresh
counters. A stop is a bug in the wiring: find the machines in the sentence and break the
loop. After the fix, `send_all(report.not_run)` runs the rest, and the stopped event needs a
look of its own. Raise a limit only when the load is real.

## Ids

An id must not be reused for a different thing: a late message to an id can reach
whatever machine holds that id now, and the library cannot tell the old holder from
the new one. Ids that are never reused (a counter, a uuid) remove the problem.

## Limits

- The derives write `::state_graph_wiring::...` paths, so the dependency must keep its
  name. A struct from another crate works: `#[derive(HoldsMachine)]` runs in that
  struct's own crate, and `impl Wired<App>` for it is written where the app is.
- The crate is `#![no_std]` plus `alloc`, and so is what its derives write. A `#![no_std]`
  library with a machine, both derives, `Wired` and `Door` is built for
  `thumbv7em-none-eabihf` by the tests (`tests/no_std_consumer`).
- The app struct takes no type parameters. A struct that holds a machine takes none either.
