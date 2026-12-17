# state-graph-wiring

Connects several `machine!` machines (see `state-graph`) in one program. You write
one struct for each machine, one struct for the app that lists them, and one
function that takes events from outside. The program owns the app, runs it and
tells you what changed.

## Using it

```toml
[dependencies]
state-graph = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<commit>" }
state-graph-wiring = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<commit>" }
# `machine!` writes paths into this crate, so it must be a dependency under this name
coded-error = { git = "https://github.com/systematic-coder/coded-error.git", rev = "ad7215039514a765872e9fa9a98e3c1a29dc1e9e", default-features = false }
```

Use the same `<commit>` for the first two. Put each machine in its own module, as the
examples do: `machine!` writes `State`, `Input`, `Effect` and more into the module around
it, so two machines in one module clash.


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
    // this machine reads nothing and never ends on its own (see "What keeps a machine alive")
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
- A row function of `machine!` sees only its state, its input and its shared data, never the
  machines beside it. What a row needs to decide on belongs in the state or the shared data;
  a fact from another machine gets there as the data of an input that the other machine's
  effect sends.
- `machine()` on a struct that holds a machine comes from the trait `HoldsMachine`, so it needs
  `use state_graph_wiring::HoldsMachine;` or `use state_graph_wiring::*;` in the module that
  calls it, tests included.
- Two rules about the starter. A machine started by another machine (`StartedBy = Turn`) must
  have that machine in its `Needs` as `SameId`, `Unique` or `Parent`, so it ends when its
  starter does; `Every` does not count, because it only counts the machines. A machine that
  should outlive its starter says why with `const MAY_OUTLIVE: Option<&'static str> =
  Some("why")`. `MAY_OUTLIVE` is an error where the starter is in `Needs` anyway, and with
  `StartedBy = Outside`, which is no machine it could outlive, and where the reason is an
  empty string.
- `impl Door for App`: `Event` is what enters the app, and `door` turns it into starts and
  restores, messages and edits. `Out` is the type of `Report::out`, the list of what the app
  hands back.

## Starting and restoring machines

- `out.spawn::<T>(id, state, shared, make)` starts a machine. The state must be the
  machine's start state, and the id must be free: otherwise the start is refused and
  the report says `wrong_start_state`, `duplicate`, `only_one`, `parent_missing` or
  `not_its_starter` (see "A machine with a parent"). `make` builds the struct around
  the `Locked` it is given; the program keeps its own `Locked`, so a machine built
  somewhere else cannot be slipped in.
- `Program::restored(|out| ..)` builds a program from saved machines, in any state,
  with `out.restore::<T>(id, value)`. It skips the start rules, runs no effect for a
  restored machine, and lists it in `report.restored::<T>()` and `report.added::<T>()`.
  `restore` also works from a normal door event.
- A start runs no effects and takes only the start state. To begin in a state that depends on
  facts, start the machine and send its first input in the same door call: the send runs
  after the start, and that move's effect runs. A machine that was started in "working"
  directly would never start its work.
- `Locked::at(state, shared)` builds a machine in any state, for tests of plain
  functions. A `Locked` can be read (`get`) and never stepped by outside code.

## Rounds and reports

A round is one event run until nothing is left to do. `send(event)` runs one round and
`send_all(events)` runs one round per event, in turn, so the second event sees everything
the first one caused. To put several things in one round, handle them in one door call.
Each call returns one `Report<App>` that holds the typed lists of what happened, the outputs in
`out`, `steps`, the number of queue items that ran, and `stopped`, `dropped` and `not_run` (see
"When a round does not end"). The lists, each as a slice:

| list | items |
|---|---|
| `added::<T>()`, `restored::<T>()`, `moved::<T>()`, `edited::<T>()`, `removed::<T>()` | `T::Id` |
| `refused::<T>()` | `(T::Id, &str)`: the id and the bare reason |
| `ignored::<T>()` | `(Option<T::Id>, &str)`: what was sent to nothing, and the `Gone::Ignore` text |
| `gone::<T>()` | `(Option<T::Id>, &dyn Code)`: the same, with the `Gone::Report` code |
| `broken::<T>()` | `Option<T::Id>`: a `send` that found nothing |

An `Option<Id>` is `None` when the message was to `Unique` or `Parent` and there was none, so
there is no id to name. A
`Program` and a `Report` can move to another thread. A program can be cloned when the app
can; stepping one copy leaves the other as it was.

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
  `SameId<..>`, `Unique<..>` (see "What keeps a machine alive") or `send_to`.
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
  move; what the `B` machines cause comes after that.
- `out.emit(output)` hands a `Door::Out` to the outside; `report.out` has them in the
  order they were pushed. All three outboxes (the door's, `on_effect`'s and `on_end`'s) can
  send to an id and emit.
- A machine that cannot take the input says so itself: the report lists it in
  `refused::<T>()` with the bare reason (`closed`, not `app.turn.closed`), and nothing
  changes. Refused starts are in the same list, with `duplicate`, `only_one` or
  `wrong_start_state`. An input the machine answers with `unchanged` runs no effect and is
  listed nowhere. A move to the same state (`=> same`) does run its effects, but the machine
  counts as moved (`report.moved::<T>()`) only if its state or its shared data differs
  afterwards.
- The effects of one move are handled in the order the machine's reactions are declared,
  each with its own outbox.
- Events, inputs, outputs, ids, states and shared data are all `Debug`, and the report prints
  some of them: keep secrets out of them.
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
  `T` (use it only for something the whole app has one of, such as a turn or a session; for
  "the one I belong to" use `SameId` or `Parent`, since `Unique<T>` is met by any one `T`, whatever
  its id. A second one is refused with `only_one`, so the app has one at most, and `Unique<T>` in
  `send` or `send_maybe` builds only when some machine has `Unique<T>` in its `Needs`); `Every<T>`,
  all machines of type `T`; `Parent<T>`, the machine of type `T` this one hangs from (see "A
  machine with a parent"); or two to four of these in a tuple.
- `fn lives_while(&self, needs) -> bool`: given what it reads, does this machine go on? A
  machine whose need is missing ends without being asked. A machine's own move counts as a
  change too: `lives_while` is asked again after it moves, so a machine that reads its own
  state ends in the round where it enters its last state.

`needs` has the shape of `Needs`:

| `Needs` | `lives_while` gets |
|---|---|
| `Nothing` | `()` |
| `SameId<T>` | `&T` |
| `Unique<T>` | `&T` |
| `Every<T>` | `&Machines<T>` (never missing, possibly empty) |
| `Parent<T>` | `Option<&T>` (`None` when this machine has no parent) |
| a tuple | a tuple of these in the same order, such as `(&Call, &Turn)` |

`&T` is the struct that holds the machine; `.machine().get()` reads the machine inside.

`lives_while` is asked only at the end of a round, after the queue is empty, and sees the
state the machines are in then. A state that a machine enters and leaves within one round is
not seen; if passing through must have a result, give that move an effect.

The program sweeps at that point. A machine is asked again only when one of its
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
  same round still reaches it. An id can be used again once its machine is removed (see
  "Ids").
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

## A machine with a parent

A machine can hang from a machine of another type that does not share its id. `Parent<T>` in
`Needs` says so, and `impl HasParent<T> for Child` says which one:
`fn parent_id(&self) -> Option<T::Id>`.

- `HasParent<T>` does nothing until `Parent<T>` is in the `Needs` of that machine. A `Needs`
  holds at most one `Parent` of each type; two of the same type fail the build.
- The program reads `parent_id` once, when the machine is added, and keeps the link. Editing
  the struct, or a different answer later, moves nothing. After a save and a restore the link
  is read again from the saved struct, so do not edit the parent field of a saved machine.
- `None` means the machine has no parent and needs nothing; `lives_while` gets `None` then,
  and only then. With a parent, `lives_while` gets `Some(&parent)`, and the child ends in the
  same sweep as its parent, before it.
- A child started by a machine (`StartedBy = Hall`) must have that machine in its own `Needs`,
  and it must be the machine that sent the start. Needing something that itself needs the
  starter does not count, and neither does `Every`. `spawn` refuses a start whose `parent_id`
  (or, with `SameId<Hall>`, whose id) names another hall than the one that sent it, or none:
  `not_its_starter`. `restore` and `MAY_OUTLIVE` machines are not asked, and `Unique` is the one
  there is, so it cannot differ.
- `spawn` also refuses a named parent that is not there (`parent_missing`). `restore` does not
  look, because the parent may be restored after its child; the sweep ends a restored child
  whose parent never came.
- A child writes to its parent with `send_maybe::<Parent<T>>(input, gone)`: a child with no
  parent, or whose parent is gone, follows `gone`. It builds only where `Parent<T>` is in the
  sender's `Needs`; `send` does not build for `Parent`.
- A parent of the machine's own type is not supported and fails the build,
  as does a circle of needs through a `Parent`.
- The impl follows Rust's rule for foreign traits: it goes in the crate that owns the child or
  the parent. When both types come from another crate, that crate holds the impl.

Here a hall starts a room with its effect, the room names its hall, and the room writes to
the hall when it finishes:

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod hall {
    state_graph::machine! {
        name: Hall;
        refusals: "app.hall";
        derive: Debug, Clone, PartialEq;
        states { Open, Shut }
        inputs { Fill { room: u32 }, Close }
        reactions { start_room -> StartRoom; }
        start: Open;
        final: [Shut];
        transitions {
            Open + Fill => same;
            Open + Close => Shut;
            Shut + Fill => refused(shut);
            Shut + Close => unchanged("already shut");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct StartRoom(pub u32);
    fn start_room(change: &Change<'_>) -> Vec<StartRoom> {
        match change.event {
            Input::Fill(fill) => vec![StartRoom(fill.room)],
            Input::Close(_) => vec![],
        }
    }
}

mod room {
    state_graph::machine! {
        name: Room;
        refusals: "app.room";
        derive: Debug, Clone, PartialEq;
        states { Quiet, Done }
        inputs { Finish }
        reactions { finished -> Finished; }
        start: Quiet;
        final: [Done];
        transitions {
            Quiet + Finish => Done;
            Done + Finish => unchanged("already done");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Finished;
    fn finished(_: &Change<'_>) -> Vec<Finished> {
        vec![Finished]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HallId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RoomId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = HallId)]
struct Hall {
    machine: Locked<hall::Hall>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = RoomId)]
struct Room {
    machine: Locked<room::Room>,
    hall: HallId,
}

#[derive(Default, Clone, Wiring)]
struct App {
    halls: Machines<Hall>,
    rooms: Machines<Room>,
}

impl HasParent<Hall> for Room {
    fn parent_id(&self) -> Option<HallId> {
        Some(self.hall)
    }
}

impl Wired<App> for Hall {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        matches!(self.machine().get().state(), hall::State::Open(_))
    }
    type StartedBy = Outside;
    fn on_effect(&self, id: &HallId, out: &mut Outbox<App, Self>, effect: hall::Effect) {
        match effect {
            // allowed because `Room` says `StartedBy = Hall`
            hall::Effect::StartRoom(hall::StartRoom(room)) => {
                let hall = *id;
                out.spawn::<Room>(RoomId(room), room::State::Quiet(room::Quiet), NoShared, move |machine| Room { machine, hall });
            }
        }
    }
}

impl Wired<App> for Room {
    // the starter is in `Needs`, as `StartedBy = Hall` requires
    type Needs = Parent<Hall>;
    fn lives_while(&self, hall: Option<&Hall>) -> bool {
        hall.is_some()
    }
    type StartedBy = Hall;
    fn on_effect(&self, _: &RoomId, out: &mut Outbox<App, Self>, effect: room::Effect) {
        match effect {
            room::Effect::Finished(_) => out.send_maybe::<Parent<Hall>>(
                hall::Input::Close(hall::Close),
                Gone::Ignore("no hall"),
            ),
        }
    }
}

enum Event {
    Hall(HallId),
    Fill(HallId, u32),
    Finish(RoomId),
    CloseHall(HallId),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Hall(id) => out.spawn::<Hall>(id, hall::State::Open(hall::Open), NoShared, |machine| Hall { machine }),
            Event::Fill(id, room) => out.send_to::<Hall>(id, hall::Input::Fill(hall::Fill { room }), Gone::Ignore("no such hall")),
            Event::Finish(id) => out.send_to::<Room>(id, room::Input::Finish(room::Finish), Gone::Ignore("no such room")),
            Event::CloseHall(id) => out.send_to::<Hall>(id, hall::Input::Close(hall::Close), Gone::Ignore("no such hall")),
        }
    }
}

let mut program = Program::<App>::new();
let _ = program.send(Event::Hall(HallId(1)));
let report = program.send(Event::Fill(HallId(1), 10));
assert_eq!(report.added::<Room>(), [RoomId(10)]);

// the room finishes and tells its hall to close; the hall ends, and the room with it
let report = program.send(Event::Finish(RoomId(10)));
assert_eq!(report.moved::<Hall>(), [HallId(1)]);
assert_eq!(report.removed::<Room>(), [RoomId(10)]);
assert!(program.app().halls.is_empty());

// closing a hall from outside ends its rooms in the same sweep
let _ = program.send_all([Event::Hall(HallId(2)), Event::Fill(HallId(2), 20)]);
let report = program.send(Event::CloseHall(HallId(2)));
assert_eq!(report.removed::<Room>(), [RoomId(20)]);
assert!(program.app().rooms.is_empty());
```

## Work outside the program is a machine of its own

A listener, a download or a timer runs outside the program. Give each such piece of work a
machine, and let the host (the code that calls `send`) follow the report:

- After each call, for each machine of that type in `report.added::<T>()` that is still in
  the app, the host starts the work. Restored machines are in `added` too.
- For each id in `report.removed::<T>()`, the host stops the work.
- The work answers with `send_to::<T>(id, input, Gone::Ignore(..))` to the id it was started
  with.

Nothing then runs for a machine that is gone, nobody can forget to stop work (the machine's
`lives_while` decides, and the sweep ends it), and an answer that comes late finds nobody and
is listed in `report.ignored::<T>()`. Every attempt is a new machine with a new id, so an
answer of an old attempt cannot reach a new one. Here a listener is opened, closed and opened
again; the answer of the first attempt comes after the second one has started:

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod listener {
    state_graph::machine! {
        name: Listener;
        refusals: "app.listener";
        derive: Debug, Clone, PartialEq;
        states { Listening, Heard, Closed }
        inputs { Hear, Close }
        start: Listening;
        final: [Closed];
        transitions {
            Listening + Hear => Heard;
            Listening + Close => Closed;
            Heard + Hear => unchanged("already heard");
            Heard + Close => Closed;
            Closed + [Hear, Close] => refused(closed);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ListenerId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = ListenerId)]
struct Listener {
    machine: Locked<listener::Listener>,
}

#[derive(Default, Clone, Wiring)]
struct App {
    listeners: Machines<Listener>,
}

impl Wired<App> for Listener {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        !matches!(self.machine().get().state(), listener::State::Closed(_))
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &ListenerId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

enum Event {
    Open(ListenerId),
    Close(ListenerId),
    // what a listener heard, tagged with the id it was started with
    Heard(ListenerId),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        let gone = Gone::Ignore("no such listener");
        match event {
            Event::Open(id) => out.spawn::<Listener>(id, listener::State::Listening(listener::Listening), NoShared, |machine| Listener { machine }),
            Event::Close(id) => out.send_to::<Listener>(id, listener::Input::Close(listener::Close), gone),
            Event::Heard(id) => out.send_to::<Listener>(id, listener::Input::Hear(listener::Hear), gone),
        }
    }
}

// The host: it keeps the program and the work that runs outside it, and starts and stops that
// work by what each report says.
struct Host {
    program: Program<App>,
    running: Vec<ListenerId>,
}

impl Host {
    fn send(&mut self, event: Event) -> Report<App> {
        let report = self.program.send(event);
        for id in report.removed::<Listener>() {
            self.running.retain(|running| running != id);
        }
        for id in report.added::<Listener>() {
            if self.program.app().listeners.contains(id) {
                self.running.push(*id);
            }
        }
        report
    }
}

let mut host = Host { program: Program::new(), running: Vec::new() };
let _ = host.send(Event::Open(ListenerId(1)));
assert_eq!(host.running, [ListenerId(1)]);

let _ = host.send(Event::Close(ListenerId(1)));
assert!(host.running.is_empty());
let _ = host.send(Event::Open(ListenerId(2)));
assert_eq!(host.running, [ListenerId(2)]);

// the first attempt answers late: nobody is there, and the second attempt is untouched
let report = host.send(Event::Heard(ListenerId(1)));
assert_eq!(report.ignored::<Listener>(), [(Some(ListenerId(1)), "no such listener")]);
assert!(report.moved::<Listener>().is_empty());

let report = host.send(Event::Heard(ListenerId(2)));
assert_eq!(report.moved::<Listener>(), [ListenerId(2)]);
```

## Values worked out from the machines

A fact about the whole app, such as how many calls are open, is a value. A person writes
three things: a struct with `impl Compute<App>`, a field `Computed<ThatStruct>` in the app
struct, and `program.value::<ThatStruct>()` outside.

- `Reads` is what the value looks at: `Every<T>` (all machines of a type, data included),
  `MayBeMissing<Unique<T>>` (the one `T`, or `None` when there is none), `Computed<Other>`
  (another value), or two to four of these in a tuple. Nothing else builds, and each other
  reader says in its error what to write instead. A bare `Unique<T>` has to be wrapped in
  `MayBeMissing`, `Parent` and `SameId` have no meaning for a value of the whole app, and
  `Computed` and `MayBeMissing` cannot stand in `Needs`.
- `compute` receives what `Reads` names and gives `Out`, which is `Clone + PartialEq + Debug +
  Send + Sync + 'static`. It must depend on nothing but its arguments: not a clock, not a
  counter, not a file. The program works it out again whenever it likes, and a value that read
  something else would be right only some of the time.
- A `Unique<T>` inside a value's `Reads` counts like one in `Needs`: it says someone relies on
  there being one `T`, so a second `T` is refused.
- A value that reads another is worked out after it. Values that read each other in a circle
  do not build. A value with no field in the app struct does not build where it is asked for or
  read; one that nothing asks for is only never worked out.
- Only code outside reads a value, with `program.value`. The door, `on_effect`, `on_end` and
  `lives_while` cannot: what they decide on comes from machines.
- `PartialEq` of a machine's states and shared data must compare everything in them. A move
  after which both are equal to what they were counts as no change: no value is worked out and
  no `lives_while` is asked. The same holds for `Out`: its `PartialEq` must compare
  everything in it, or a change in a skipped field is reported as no change and nobody is told.

When it is worked out: once when the program is built (`Program::new`), and once at the end
of each `send`, `send_all` and `restored`, after the last sweep, also when a limit stopped the
call. A call that added, moved, edited and removed nothing works out nothing. For `send_all`
the call is the whole list of events, so a value is worked out once however many events it
holds.

`report.computed_changed` lists, by name (the full path when two values share a name) and in
the order values are worked out, the values whose output at the end of the call differs from
the output at its start. A value that changed and changed back is not listed, nor is one that
was worked out and came out the same.

What it costs: a value is worked out from scratch, so its cost is the cost of its `compute`
(a value that reads `Every<Call>` goes over every call), once for each call that changed
anything. Nothing is remembered about what a value read, so there is no way for it to go
stale. With 1,000 calls, two values that each go over every call (one counts the open ones,
one sums the length of their texts) added about 10 microseconds to an event that edits a
call, in a release build (about 12 against about 2.5 for an event that changes nothing); keep
`compute` small, and make a value read other values rather than all machines where it can.
A program is cloned with its values, and a clone works on its own.

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Running, Finished }
        inputs { Finish }
        start: Running;
        final: [Finished];
        transitions {
            Running + Finish => Finished;
            Finished + Finish => unchanged("already finished");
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

// the app lists the values it holds, in any order
#[derive(Default, Clone, Wiring)]
struct App {
    calls: Machines<Call>,
    summary: Computed<Summary>,
    open: Computed<OpenCount>,
}

struct OpenCount;
impl Compute<App> for OpenCount {
    type Reads = Every<Call>;
    type Out = usize;
    fn compute(calls: &Machines<Call>) -> usize {
        calls
            .iter()
            .filter(|(_, call)| matches!(call.machine.get().state(), call::State::Running(_)))
            .count()
    }
}

// a value that reads a value is worked out after it
struct Summary;
impl Compute<App> for Summary {
    type Reads = (Computed<OpenCount>, Every<Call>);
    type Out = String;
    fn compute((open, calls): (&usize, &Machines<Call>)) -> String {
        format!("{open} of {} open", calls.len())
    }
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

enum Event {
    Start(CallId),
    Finish(CallId),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Start(id) => out.spawn::<Call>(
                id,
                call::State::Running(call::Running),
                NoShared,
                |machine| Call { machine },
            ),
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Ignore("no such call"),
            ),
        }
    }
}

let mut program = Program::<App>::new();
// right before the first event
assert_eq!(program.value::<OpenCount>(), &0);

let report = program.send_all([Event::Start(CallId(1)), Event::Start(CallId(2))]);
assert_eq!(program.value::<Summary>(), "2 of 2 open");
// in the order they are worked out: a value after the values it reads
assert_eq!(report.computed_changed, ["OpenCount", "Summary"]);

let report = program.send(Event::Finish(CallId(1)));
assert_eq!(program.value::<Summary>(), "1 of 2 open");
assert_eq!(report.computed_changed, ["OpenCount", "Summary"]);

// a call that changes no machine works out no value
let report = program.send(Event::Finish(CallId(1)));
assert!(report.computed_changed.is_empty());

// a clone has its own values
let mut copy = program.clone();
let _ = copy.send(Event::Finish(CallId(2)));
assert_eq!(copy.value::<OpenCount>(), &0);
assert_eq!(program.value::<OpenCount>(), &1);
```

## A value for each machine

A list on a screen has one row for each call. A value for each machine is that row: one
`Out` for each machine of one type, kept by the program. A person writes a struct with
`impl ComputeEach<App>` (`type Of` is the machine type, `Reads`, `Out`, and
`compute(id, reads)`), a field `ComputedEach<ThatStruct>` in the app struct, and asks
`program.value_of::<ThatStruct>(&id)` for one row (`None` only when that machine is not
there) or `program.values_of::<ThatStruct>()` for all rows in id order.

- `Reads` is what the whole-app values may read (`Every<T>`, `MayBeMissing<Unique<T>>`,
  `Computed<Other>`, tuples), and also `SameId<Of>` bare, since that machine is always there
  while its row is worked out, and `MayBeMissing<SameId<Other>>` for the machine of another
  type with the same id. `Parent` does not build, and neither does reading another value for
  each machine; each error says what to write instead. A whole-app value cannot read
  `SameId`: it has no id.
- Rows are worked out like the whole-app values: again in full, never patched, once at the end
  of each call that added, moved, edited or removed a machine, and once when the program is
  built, after all whole-app values. A call that changed nothing works out nothing.
  `compute` must read nothing but its arguments, and its output must be small, since it is
  kept, compared and cloned.
- `report.each_changed::<ThatStruct>()` lists the ids of machines that were added in the call,
  or whose row differs between the start and the end of the call, and that are still there, in
  id order. A row that changed and changed back is not listed. A machine whose id was used
  again in the same call has a fresh row and is listed. A machine that went away is in
  `report.removed::<Of>()` and has no row.
- The cost is one `compute` for every machine of the type, for every call that changed
  anything, so a list of a thousand machines works a thousand rows out for each event, even
  when one row changed. With 1,000 calls, each row holding the call's title and whether its
  approval is there, a release build took about 0.3 milliseconds per event that edits one
  title when titles are 8 characters long, and about 0.5 milliseconds when they are 2,000
  characters long, against 2 microseconds for an event that changes nothing. The work grows
  with the number of machines and the size of `Out`: keep `Out` small (an id, a flag, a short
  text), and keep what is large in the machine.
- Many events at once, such as streamed text that comes in pieces, are best collected and handed
  over in one `send_all` for each frame that is drawn: the values and the rows are worked out
  once for the whole list, not once for each event. With 1,000 calls, 100 edits of one title
  took about 26 milliseconds sent one at a time and about 0.5 milliseconds in one
  `send_all`, in a release build. The events still run one after the other, each seeing what
  the one before did; only the values wait.

A screen that draws a list first erases the rows in `removed` and then draws again those in
`each_changed`. The order matters: an id that was used again in the call is in both lists, and
its row is there. A screen that starts with a program from `restored` draws `values_of` once.

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Running, Finished }
        inputs { Finish }
        start: Running;
        final: [Finished];
        transitions {
            Running + Finish => Finished;
            Finished + Finish => unchanged("already finished");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<call::Call>,
    title: String,
}

#[derive(Default, Clone, Wiring)]
struct App {
    calls: Machines<Call>,
    rows: ComputedEach<Row>,
}

// what one row of the list shows
struct Row;
impl ComputeEach<App> for Row {
    type Of = Call;
    type Reads = SameId<Call>;
    type Out = String;
    fn compute(id: &CallId, call: &Call) -> String {
        let done = matches!(call.machine.get().state(), call::State::Finished(_));
        format!("{}: {}{}", id.0, call.title, if done { " (done)" } else { "" })
    }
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

enum Event {
    Start(CallId, String),
    Retitle(CallId, String),
    Finish(CallId),
}

impl Door for App {
    type Event = Event;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        match event {
            Event::Start(id, title) => out.spawn::<Call>(
                id,
                call::State::Running(call::Running),
                NoShared,
                move |machine| Call { machine, title },
            ),
            Event::Retitle(id, title) => {
                out.edit::<Call>(id, Gone::Ignore("no such call"), move |call| {
                    call.title = title
                })
            }
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Ignore("no such call"),
            ),
        }
    }
}

// the screen: the rows it shows, by id
let mut screen = std::collections::BTreeMap::new();
let mut program = Program::<App>::new();

let mut show = |program: &mut Program<App>, event: Event| -> usize {
    let report = program.send(event);
    // first what went away, then what is new or differs: an id used again is in both lists
    for id in report.removed::<Call>() {
        screen.remove(id);
    }
    let mut drawn = 0;
    for id in report.each_changed::<Row>() {
        if let Some(row) = program.value_of::<Row>(id) {
            screen.insert(*id, row.clone());
            drawn += 1;
        }
    }
    drawn
};

assert_eq!(show(&mut program, Event::Start(CallId(1), "one".into())), 1);
assert_eq!(show(&mut program, Event::Start(CallId(2), "two".into())), 1);
// one row changed, so one row is drawn again
assert_eq!(show(&mut program, Event::Retitle(CallId(2), "second".into())), 1);
assert_eq!(show(&mut program, Event::Finish(CallId(1))), 1);
// nothing changed, so nothing is drawn
assert_eq!(show(&mut program, Event::Finish(CallId(1))), 0);
assert_eq!(screen[&CallId(1)], "1: one (done)");
assert_eq!(screen[&CallId(2)], "2: second");
assert_eq!(program.values_of::<Row>().count(), 2);
```

## A picture of the wiring, kept in a file

`Program::<App>::picture().text()` is a text made from the types alone: for each machine its
id type, what starts it, its `Needs` as written, and `may outlive: "why"` where it says so,
then the order the sweep removes machine types in. An app that has values gets a block for
them too, with what each one reads and the order they are worked out in, and a block for the
values of each machine with the machine type (`of Call`) and what they read. Nothing runs and nothing is written by the
crate. A project keeps the text in a committed file with `assert_file_current` from
`state-graph-diagram` (a dev-dependency): a missing or changed file is rewritten and the test
fails once, and the next run passes. Commit the file and read its diff, since a forgotten
`Needs` entry shows as one changed line. Names are short while they are unique among the app's
machines, and are paths when two share a name.

The text ends by saying what it does not show: `lives_while`, what is sent to whom, what a door
function edits, and the bodies of functions (and, for an app with values, what `compute` works
out).

```rust
use state_graph_diagram::assert_file_current;
use state_graph::NoShared;
use state_graph_wiring::*;

mod turn {
    state_graph::machine! {
        name: Turn;
        refusals: "app.turn";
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TurnId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);

#[derive(Clone, HoldsMachine)]
#[machine(id = TurnId)]
struct Turn {
    machine: Locked<turn::Turn>,
}

#[derive(Clone, HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<turn::Turn>,
}

#[derive(Default, Clone, Wiring)]
struct App {
    turns: Machines<Turn>,
    calls: Machines<Call>,
}

impl Wired<App> for Turn {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &TurnId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Wired<App> for Call {
    type Needs = Unique<Turn>;
    fn lives_while(&self, _turn: &Turn) -> bool {
        true
    }
    type StartedBy = Turn;
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

impl Door for App {
    type Event = ();
    type Out = ();
    fn door(_: &mut Outbox<App, Outside>, (): ()) {}
}

// the test a project writes: it fails once when the file is stale, and then passes
fn the_picture_is_current() {
    assert_file_current("tests/wiring.txt", &Program::<App>::picture().text());
}

let text = Program::<App>::picture().text();
assert!(text.contains("Call   id CallId   started by Turn      needs Unique<Turn>"));
assert!(text.contains("removed in this order: Call, Turn"));
```

## A complete example

Three machines. A turn starts calls and their approvals with an effect (`StartedBy = Turn`); a
call needs the one turn; an approval needs its call (`SameId`) and the turn, as a tuple. It shows
`send::<SameId<..>>`, `on_end` with `emit`, and `Gone::Report`.

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod turn {
    state_graph::machine! {
        name: Turn;
        refusals: "app.turn";
        derive: Debug, Clone, PartialEq;
        states { Working, Closed }
        inputs { Ask { call: u32 }, Close }
        reactions { start_call -> StartCall; }
        start: Working;
        final: [Closed];
        transitions {
            Working + Ask => same;
            Working + Close => Closed;
            Closed + Ask => refused(closed);
            Closed + Close => unchanged("already closed");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct StartCall(pub u32);
    fn start_call(change: &Change<'_>) -> Vec<StartCall> {
        match change.event {
            Input::Ask(ask) => vec![StartCall(ask.call)],
            Input::Close(_) => vec![],
        }
    }
}

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Asking, Running, Done }
        inputs { Allow, Finish }
        start: Asking;
        final: [Done];
        transitions {
            Asking + Allow => Running;
            Asking + Finish => refused(not_allowed);
            Running + Allow => unchanged("already allowed");
            Running + Finish => Done;
            Done + [Allow, Finish] => refused(done);
        }
    }
}

mod approval {
    state_graph::machine! {
        name: Approval;
        refusals: "app.approval";
        derive: Debug, Clone, PartialEq;
        states { Waiting, Answered }
        inputs { Yes }
        reactions { allow -> AllowCall; }
        start: Waiting;
        final: [Answered];
        transitions {
            Waiting + Yes => Answered;
            Answered + Yes => unchanged("already answered");
        }
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct AllowCall;
    fn allow(_: &Change<'_>) -> Vec<AllowCall> {
        vec![AllowCall]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TurnId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);

#[derive(HoldsMachine)]
#[machine(id = TurnId)]
struct Turn {
    machine: Locked<turn::Turn>,
}
#[derive(HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<call::Call>,
}
// The same id type as `Call`, so `SameId<Call>` is the call this approval is for.
#[derive(HoldsMachine)]
#[machine(id = CallId)]
struct Approval {
    machine: Locked<approval::Approval>,
}

#[derive(Default, Wiring)]
struct App {
    turns: Machines<Turn>,
    calls: Machines<Call>,
    approvals: Machines<Approval>,
}

/// A code of your own for a message whose target is gone.
#[derive(Debug)]
struct NoSuchCall;
impl Code for NoSuchCall {
    fn code(&self) -> &'static str {
        "app.no_such_call"
    }
}

impl Wired<App> for Turn {
    type StartedBy = Outside;
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        matches!(self.machine.get().state(), turn::State::Working(_))
    }
    fn on_effect(&self, _: &TurnId, out: &mut Outbox<App, Self>, effect: turn::Effect) {
        match effect {
            // allowed because `Call` and `Approval` say `StartedBy = Turn`
            turn::Effect::StartCall(turn::StartCall(id)) => {
                out.spawn::<Call>(CallId(id), call::State::Asking(call::Asking), NoShared, |machine| Call { machine });
                out.spawn::<Approval>(CallId(id), approval::State::Waiting(approval::Waiting), NoShared, |machine| Approval { machine });
            }
        }
    }
}

impl Wired<App> for Call {
    type StartedBy = Turn;
    type Needs = Unique<Turn>; // no second turn can start, and no call outlives the turn
    fn lives_while(&self, _turn: &Turn) -> bool {
        !matches!(self.machine.get().state(), call::State::Done(_))
    }
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
    fn on_end(&self, id: &CallId, out: &mut Outbox<App, Nothing>) {
        let finished = matches!(self.machine.get().state(), call::State::Done(_));
        out.emit(if finished { Out::Finished(*id) } else { Out::Cancelled(*id) });
    }
}

impl Wired<App> for Approval {
    type StartedBy = Turn;
    type Needs = (SameId<Call>, Unique<Turn>);
    fn lives_while(&self, (call, _turn): (&Call, &Turn)) -> bool {
        matches!(call.machine().get().state(), call::State::Asking(_))
    }
    fn on_effect(&self, _: &CallId, out: &mut Outbox<App, Self>, effect: approval::Effect) {
        match effect {
            // `SameId<Call>` is in `Needs`, so `send` and not `send_maybe`
            approval::Effect::AllowCall(_) => out.send::<SameId<Call>>(call::Input::Allow(call::Allow)),
        }
    }
}

enum Event {
    Open(TurnId),
    Ask(TurnId, u32),
    Yes(CallId),
    Finish(CallId),
    Close(TurnId),
}
#[derive(Debug, PartialEq)]
enum Out {
    Finished(CallId),
    Cancelled(CallId),
}

impl Door for App {
    type Event = Event;
    type Out = Out;
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        let no_turn = Gone::Ignore("the turn is over");
        match event {
            Event::Open(id) => out.spawn::<Turn>(id, turn::State::Working(turn::Working), NoShared, |machine| Turn { machine }),
            Event::Ask(id, call) => out.send_to::<Turn>(id, turn::Input::Ask(turn::Ask { call }), no_turn),
            Event::Yes(id) => out.send_to::<Approval>(id, approval::Input::Yes(approval::Yes), Gone::Report(&NoSuchCall)),
            Event::Finish(id) => out.send_to::<Call>(id, call::Input::Finish(call::Finish), Gone::Report(&NoSuchCall)),
            Event::Close(id) => out.send_to::<Turn>(id, turn::Input::Close(turn::Close), no_turn),
        }
    }
}

let mut program = Program::<App>::new();
let report = program.send_all([Event::Open(TurnId(1)), Event::Ask(TurnId(1), 7), Event::Ask(TurnId(1), 8)]);
assert_eq!(report.added::<Approval>(), [CallId(7), CallId(8)]);
// a move to the same state is not listed as moved, but its effect ran and started the calls
assert!(report.moved::<Turn>().is_empty());

// a second turn is refused, because `Unique<Turn>` is needed
let report = program.send(Event::Open(TurnId(2)));
assert_eq!(report.refused::<Turn>(), [(TurnId(2), "only_one")]);

// the answer moves the call, and the approval ends because its call no longer asks
let report = program.send(Event::Yes(CallId(7)));
assert_eq!(report.moved::<Call>(), [CallId(7)]);
assert_eq!(report.removed::<Approval>(), [CallId(7)]);

let report = program.send(Event::Finish(CallId(7)));
assert_eq!(report.out, [Out::Finished(CallId(7))]);
let report = program.send(Event::Finish(CallId(7)));
assert_eq!(report.gone::<Call>()[0].1.code(), "app.no_such_call");
let report = program.send(Event::Finish(CallId(8)));
// an input a machine refuses is listed with the bare reason
assert_eq!(report.refused::<Call>(), [(CallId(8), "not_allowed")]);

// closing the turn ends what needs it: approval 8, then call 8, then the turn
let report = program.send(Event::Close(TurnId(1)));
assert_eq!(report.out, [Out::Cancelled(CallId(8))]);
assert_eq!(report.removed::<Turn>(), [TurnId(1)]);
assert!(program.app().calls.is_empty());
```

## When a round does not end

Machines that answer each other can send forever, and machine types that start each other
can too. Three limits end such a round. All count from the start of the round, and all can
be set on the `Program`.

Each limit is a setter on the program, such as `program.cap_steps(n)`, and holds for every
later round.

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

## After a panic

A panic inside a call (in a `compute`, a handler or the door) that is caught by the caller
leaves the program half-done: machines changed by the steps before it stay changed, the
values are not worked out again, and the rest of the round never ran. Throw the program away
and build a new one, with `Program::restored` from what was saved.

## Ids

An id can be used again once its machine is removed, and the new machine starts fresh. An
id is not a ticket: a late message to it reaches whatever machine holds it now, and the
library cannot tell the old holder from the new one, so an id should not be reused for a
different thing. Ids that are never reused (a counter, a uuid) remove the problem.

## Limits

- The derives write `::state_graph_wiring::...` paths, so the dependency must keep its
  name. A struct from another crate works: `#[derive(HoldsMachine)]` runs in that
  struct's own crate, and `impl Wired<App>` for it is written where the app is.
- The crate is `#![no_std]` plus `alloc`, and so is what its derives write. A `#![no_std]`
  library with a machine, both derives, `Wired` and `Door` is built for
  `thumbv7em-none-eabihf` by the tests (`tests/no_std_consumer`).
- The app struct takes no type parameters. A struct that holds a machine takes none either.
