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
  type whose effect starts it) and `on_effect`, which gets the machine's id, an outbox
  and the effect. `on_end` has a default that does nothing.
- `impl Door for App`: `Event` is what enters the app, and `door` turns it into starts and
  restores. `Out` is the type of `Report::out`, the list of what the app hands back; nothing
  writes to it yet.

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

## Rounds and reports

A round is one event run until nothing is left to do. `send(event)` runs one round and
`send_all(events)` runs one round per event, in turn. Each call returns one `Report`
that holds the typed lists of what happened (`added::<T>()`, `restored::<T>()`,
`refused::<T>()`) and the outputs in `out`. A `Program` and a `Report` can move to
another thread.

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
