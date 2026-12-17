# state-graph

A Rust library for declaring a state machine once and getting a pure function
that computes the next state.

Most UIs and services are state machines that nobody declared. Once a toggle
saves to a server it has more states (`TurningOn`) and inputs people forget to
handle (a tap while `TurningOn`), and the slower reply wins. Here you declare
the states, the inputs and one row per (state, input) pair. The `machine!` macro
turns that table into types and a `transition(&state, &input)` function. A missing
pair is a compile error. A refused input gives a coded reason and changes nothing;
nothing is silently ignored.

## Example: the Toggle

```rust
use state_graph::{machine, Machine, Step};

machine! {
    name: Toggle;
    refusals: "app.toggle";
    derive: Debug, Clone, PartialEq;

    states { Off, TurningOn, On, TurningOff }
    inputs { Tap, Saved, Failed }

    start: Off;
    final: [];

    transitions {
        Off        + Tap    => TurningOn;
        Off        + Saved  => refused(not_saving);
        Off        + Failed => refused(not_saving);
        TurningOn  + Tap    => refused(busy);
        TurningOn  + Saved  => On;
        TurningOn  + Failed => Off;
        On         + Tap    => TurningOff;
        On         + Saved  => refused(not_saving);
        On         + Failed => refused(not_saving);
        TurningOff + Tap    => refused(busy);
        TurningOff + Saved  => Off;
        TurningOff + Failed => On;
    }
}

let step = Toggle::transition(&State::Off(Off), &Input::Tap(Tap));
assert_eq!(step, Step::Moved(State::TurningOn(TurningOn)));
```

To run several machines in one program, where one machine's effect becomes another's input,
see `state-graph-wiring`.

A second `Tap` while `TurningOn` gives `Step::Refused(Refusal::Busy)`, whose code
is `app.toggle.busy`. A refusal carries only its reason: the caller still holds the
state, so a refusal cannot change it.

## Declaring a machine

- `states` and `inputs` list the names. Either may carry data:
  `Sending { text: String, request: u64 }`, `Answer { request: u64 }`.
- `transitions` has one row per (state, input) pair. A row names its targets
  (`=> A` or `=> A | B`), its refusals (`=> refused(reason)`), `unchanged` when
  the row may leave everything as it was (see "Unchanged" below), and optionally
  a row function (`by f`).
- `shared:` (optional, after `inputs`) declares data that lives next to the state
  and is not part of it (see "Shared data" below).
- `given { .. }` (optional, after `shared`) declares facts the caller supplies
  for each step. `reactions { .. }` (optional, after `given`) lists the functions
  that turn a move into effects. The header order is fixed: `shared`, `given`,
  `reactions`, then `start`. A block out of order is a build error that says
  which one it must follow.
- `derive:` (optional) applies to the state and input structs, the `State` and
  `Input` enums and each row's result enum. Without it nothing is derived, so
  `assert_eq!` on a `Step` needs `Debug, PartialEq`. Refusal enums always derive
  `Debug, Clone, Copy, PartialEq, Eq`.
- `start` is the first state, `final` lists states with no way out. The build
  fails on unreachable states and dead ends; `reach_final;` and `acyclic;` add
  checks. There are no wildcard rows.

### Grouped rows

Several rows that give the same plain answer can share one line. A group is a
bracketed list of names on the state side, the input side, or both:

```ignore
[Idle, Done] + Pause => refused(not_uploading);
Closed + [LoadSent, Ready] => refused(closed);
```

A group stands for one row per pair of names, so the first line above is the two
rows `Idle + Pause` and `Done + Pause`. Every name is written out: there is no
"all" and no "rest". A grouped row without `by` has exactly one result, either
`refused(reason)` or one unit target. Several results or a target that holds data
need a function, and a group may name one (see "Group functions" below). A group
that names a target with data and no function gets the usual "row needs a function"
error.

The groups are expanded before any check runs. A pair you leave out is still a
`missing row` error, a pair written twice (inside a group, or also as its own
row) is still a `duplicate row` error pointing at the repeated name, and `GRAPH`
and the diagrams list one row per pair, the same as for a table written row by
row.

### Row functions

A row whose only target is a unit state (no data) needs no function. Every other
row that can move names one. This fragment relies on the `Sending` and `Answer`
types of a larger machine, so it is not compiled:

```ignore
fn matches_request(
    s: &Sending,
    i: &Answer,
) -> Result<SendingAnswer, SendingAnswerRefusal> {
    if i.request == s.request {
        Ok(SendingAnswer::Answered(Answered { request: s.request }))
    } else {
        Err(SendingAnswerRefusal::StaleAnswer)
    }
}
```

- It takes the old state and the input by reference, and the shared data as
  `&mut` when the machine declares any. To build a target from state data, clone
  what it needs.
- It returns one of the row's declared targets, or one of its declared refusals
  (each row has its own result and refusal types, such as `SendingAnswer` and
  `SendingAnswerRefusal`, so an undeclared target or reason does not compile).
  A refusal returns only the reason, so it cannot change anything. A function
  that returns the state itself does not compile: the generated code binds each row
  function to a typed function pointer, so a wrong signature is one type error at
  the function's name in the table.
- It sees the state, the input and the shared data, nothing else. A value to
  compare against must be a field of one of them.
- It must not read a clock, a global or a thread-local. Rust cannot stop that,
  so lint for it (see below).

Several refusals in one row are written as alternatives, each with its own
`refused(..)`, after the targets; the row's refusal type has one variant per reason. A
row that has a function but no `refused(..)` still has a refusal type to name in the
signature (it has no variants). `Running::apply` gives `Applied::Refused { reason }`;
the code is `reason.code()`, from `coded_error::CodedError`:

```rust
use coded_error::CodedError;
use state_graph::{machine, Applied, Running};

machine! {
    name: Gate;
    refusals: "app.gate";
    derive: Debug, Clone, PartialEq;

    states { Shut, Open, Wedged }
    inputs { Push { force: u32 }, Lock }

    start: Shut;
    final: [Open, Wedged];

    transitions {
        Shut + Push => Open | refused(too_light) | refused(stuck) by push;
        Shut + Lock => Wedged | Open by lock;
        Open + Push => refused(open);
        Open + Lock => refused(open);
        Wedged + Push => refused(wedged);
        Wedged + Lock => refused(wedged);
    }
}

fn push(_s: &Shut, i: &Push) -> Result<ShutPush, ShutPushRefusal> {
    match i.force {
        0 => Err(ShutPushRefusal::TooLight),
        1 => Err(ShutPushRefusal::Stuck),
        _ => Ok(ShutPush::Open(Open)),
    }
}

// no `refused(..)` in the row, so `ShutLockRefusal` has no variants
fn lock(_s: &Shut, _i: &Lock) -> Result<ShutLock, ShutLockRefusal> {
    Ok(ShutLock::Wedged(Wedged))
}

let mut gate = Running::<Gate>::start(State::Shut(Shut));
match gate.apply(&Input::Push(Push { force: 1 })) {
    Applied::Refused { reason } => assert_eq!(reason.code(), "app.gate.stuck"),
    _ => panic!("expected a refusal"),
}
assert!(matches!(gate.apply(&Input::Lock(Lock)), Applied::Moved { .. }));
```

### Group functions

A group may name one function with `by f`. Use a group function when the answer does
not depend on which state the machine is in, and a row of its own when it does.

```ignore
[Choosing, Passphrase] + UseKey => Choosing | Passphrase | refused(not_offered) by use_key;
[Showing, Hidden] + Refresh => same | unchanged by refresh;
[Idle, Busy] + Queue => same | refused(queue_full) by queue_up;
```

- The function takes the input, then the shared data when the machine declares
  any, then `&Given` when it declares any. It never sees the state, so a function
  that takes the state is one type error at its name. A row that needs its state is
  written on its own. Brackets make a group function, also around one name:
  `[A] + X => B by f` takes the input only, and `A + X => B by f` takes the state.
- A group lists one or more targets, or `same`, and any `refused(..)` and
  `unchanged` with them. `same` with another target is a build error: list the
  states instead.
- The types are named after the function: `UseKeyResult` has one variant per target,
  plus `Same` and `Unchanged` when the group lists them, and `UseKeyRefusal` has
  one variant per `refused(..)` code. When `same` is the only answer besides
  refusals the function returns `Result<(), QueueUpRefusal>` and has no result
  type. With no `refused(..)` in the group (`[A, B] + Note => same by bump;`) the
  refusal type has no variants. A group whose only answers are refusals may name a
  function too, as a single row may.
- `same` names the state the machine is in. It is a move, so reactions run, even
  though the state did not change. A unit state is rebuilt; a state that carries
  data is cloned, so it must be `Clone`. `unchanged` is not a move: nothing runs
  and the function's changes to shared data are dropped. `A + Ping => same;` (no
  function) also stays and moves. `A + Ping => same | unchanged by f;` works for a
  single state with the same function form.
- A target may be one of the group's own states. Whatever the function builds
  replaces the state, so a target with data takes the data from the function.
- Shared data is `&mut` as for a row function, or `&` when every target is listed
  in `except`. A group that lists a state in `except` is the usual "a row leaves
  ..." error. The machine must declare `shared` only when `same` is the only answer
  besides refusals, since changing shared data is then the function's only job.
- One input per group, and a function belongs to one group or row. Generated
  names that clash with a state, an input or another generated name are a
  "generated name clash" error at the function's name.
- A group is still one row per pair for every check, `GRAPH`, the diagrams and the
  effects file.

A group with targets:

```rust
mod door {
    use state_graph::machine;

    machine! {
        name: Door;
        refusals: "app.door";
        derive: Debug, Clone, PartialEq;

        states { Shut, Ajar, Open }
        inputs { Push, Slam }

        start: Shut;
        final: [];

        transitions {
            [Shut, Ajar] + Push => Ajar | Open | refused(locked) by push;
            Open + Push => refused(already_open);
            [Shut, Ajar, Open] + Slam => Shut;
        }
    }

    fn push(_i: &Push) -> Result<PushResult, PushRefusal> {
        Ok(PushResult::Open(Open))
    }
}

use state_graph::{Machine, Step};
let step = door::Door::transition(
    &door::State::Shut(door::Shut),
    &door::Input::Push(door::Push),
);
assert_eq!(step, Step::Moved(door::State::Open(door::Open)));
```

`same` or `unchanged`, chosen at run time:

```rust
mod page {
    use state_graph::machine;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Views {
        pub stale: bool,
    }

    machine! {
        name: Page;
        refusals: "app.page";
        derive: Debug, Clone, PartialEq;

        states { Showing, Hidden }
        inputs { Refresh, Toggle }
        shared: Views;

        start: Showing;
        final: [];

        transitions {
            [Showing, Hidden] + Refresh => same | unchanged by refresh;
            Showing + Toggle => Hidden;
            Hidden + Toggle => Showing;
        }
    }

    fn refresh(_i: &Refresh, views: &mut Views) -> Result<RefreshResult, RefreshRefusal> {
        if views.stale {
            views.stale = false;
            Ok(RefreshResult::Same)
        } else {
            Ok(RefreshResult::Unchanged)
        }
    }
}

use state_graph::{Applied, Running};
let mut run = Running::<page::Page>::new(
    page::State::Hidden(page::Hidden),
    page::Views { stale: true },
);
assert!(matches!(run.apply(&page::Input::Refresh(page::Refresh)), Applied::Moved { .. }));
assert!(matches!(run.apply(&page::Input::Refresh(page::Refresh)), Applied::Unchanged));
```

`same` as the only answer besides refusals, to change shared data:

```rust
mod desk {
    use state_graph::machine;

    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct Books {
        pub queued: u32,
    }

    machine! {
        name: Desk;
        refusals: "app.desk";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy }
        inputs { Queue, Switch }
        shared: Books;

        start: Idle;
        final: [];

        transitions {
            [Idle, Busy] + Queue => same | refused(queue_full) by queue_up;
            Idle + Switch => Busy;
            Busy + Switch => Idle;
        }
    }

    fn queue_up(_i: &Queue, books: &mut Books) -> Result<(), QueueUpRefusal> {
        books.queued += 1;
        if books.queued > 2 {
            return Err(QueueUpRefusal::QueueFull);
        }
        Ok(())
    }
}

use state_graph::{Applied, Running};
let mut run = Running::<desk::Desk>::new(desk::State::Busy(desk::Busy), desk::Books::default());
assert!(matches!(run.apply(&desk::Input::Queue(desk::Queue)), Applied::Moved { .. }));
assert_eq!(run.shared().queued, 1);
```

### Shared data

Some data belongs to the whole machine and is not a state: a running count, a
book of records. Declare it once:

```ignore
shared: Books;
shared: Books except [Closed];
```

- The type must be `Clone` and at least as visible as the machine's generated
  items. A private or `pub(crate)` type in a `pub` machine fails with rustc's
  E0446 at the `shared:` line.
- A row function gets it as a third parameter, `&mut Books` (`&Books` in one case, below). The function changes
  a working copy. The copy replaces the real data only when the row moves to a
  state. A refusal or an `unchanged` answer drops it, so a function that changed
  the data and then refused leaves no trace. A row without a function leaves the
  data as it was.
- `except [Closed]` lists final states that have no shared data. `Running::shared()`
  and `Change::new_shared` are `Option<&Books>`, `None` there. Only a final state
  can be listed. No row may leave a listed state, and no row on it may have a
  function (write `refused(..)` or `unchanged(..)`).
- A row function gets `&mut Books` when it can move to a state that has shared data
  and when it has no target at all. A row whose targets are all listed in `except`
  gets `&Books`: it may read the data, but writing is a build error, because the
  data is gone after the move and the write would be lost. Writing through it
  fails with "cannot assign ... behind a `&` reference", and a function written
  with `&mut Books` fails with a type error at its name ("types differ in
  mutability"). Rustc's message does not say why the row is read-only; this is the
  rule. A value worth keeping when the machine ends belongs in the final state's
  own data (`Closed { total: u32 }`), not in the shared data.
- A row with several targets, some listed and some not, keeps `&mut Books`. What
  it writes counts when it moves to a state with data, and is lost when it moves
  to a listed state. After a move into a listed state a reaction sees only
  `old_shared`, the value from before the row, and `new_shared` is `None`.
- `GRAPH.shared` and `GRAPH.shared_except` record the declaration.

### Unchanged

An input can be expected and still change nothing: a refresh while the page is
current, a late echo of something already done. Two forms say so:

```ignore
Gone    + Close   => unchanged("already closed");
Showing + Refresh => Showing | unchanged by update;
```

- `unchanged("why")` is the whole row: no target, no function, and a reason in
  quotes. The answer is always `Step::Unchanged`. It may stand on a final state
  and in a group. Combined with a target or a function it is a build error.
- `| unchanged by f` lists `unchanged` next to the other answers. The function
  decides at run time and gives no reason, since the reason is in the function.
  Write the targets first, then `refused(..)` and `unchanged` in either order,
  then `by f`. The row's result type gets an `Unchanged` variant only when the
  row lists it (`ShowingRefresh::Unchanged`). A row with no target may do this too
  (`Gone + Refresh => refused(gone) | unchanged by late`).
- Bare `unchanged` alone, or without `by f`, is a build error. `same | unchanged by f`
  is the form for a row that stays or changes nothing (see "Group functions").
- Like a refusal, `unchanged` changes neither state nor shared data. A function
  that answers `Unchanged` after changing the shared data loses those changes, so
  decide first, then change.
- `unchanged` is not a target: it adds no edge, so the reachability, dead-end,
  acyclic and `reach_final` checks ignore it. `GRAPH` records it as
  `RowUnchanged::Always("why")` or `RowUnchanged::Decided`.

### Names

- Each `machine!` call generates `State`, `Input`, `Refusal` and one struct per
  state and input, so put each machine in its own module. States and inputs share one
  set of names: a state and an input called `Open` is a build error ("duplicate name"),
  so name the input for the act (`Listen`).
- Refusal codes come from the machine's `refusals:` namespace, such as
  `"app.toggle"`. It needs two or more dot-separated segments of
  `[a-z][a-z0-9_]*`. Each reason adds one more segment.
- Do not name a state or input `State`, `Input`, `Effect`, `Change`, `Shared`,
  `Given`, `Refusal`, `Step`, `Machine`, `Unchanged`, `same` or `unchanged`.
- The `GRAPH` constant keeps field and function text as the raw tokens you wrote.
  `Vec<u8>` appears as `Vec < u8 >`, and `a::b` as `a :: b`.

## A machine across several files

The table stays in one `machine!` call, because the missing-row, reachability and
dead-end checks need the whole table. Row functions are named by path, so they can
live next to it. One module per machine:

```text
compose/
  mod.rs        mod machine; mod rows; mod tests;  pub use machine::*;
  machine.rs    use super::rows;  the machine! call, rows say `by rows::edit`
  rows.rs       use super::*;     the row functions
  reactions.rs  use super::*;     the reaction functions (`reactions { f -> T; }`)
  tests.rs      use super::*;     the tests
```

`pub use machine::*` hands the generated types (`State`, `Input`, the row result
enums, `Given`, `Effect`) to the sibling files, so `rows.rs` starts with
`use super::*;`. Grouped rows keep the table short. In atc the table is about 130
lines of 3,508, the row functions about 860 and the tests 2,095. `tests/split_machine.rs`
builds this layout from real files. A path to a module that does not exist (`by rows::edit`
with no `mod rows;`) fails the build with rustc's "cannot find module" error at the
table line.

## The consumer pattern

The library computes what one input does and returns it; it never carries
anything out. The consumer:

1. Reads the relevant fields of its stored record into a `Running<Machine>`: the
   thin state and the shared data.
2. Calls `running.apply(&input)`, or `apply_with(&input, &given)` when the
   machine declares given facts. It returns an `Applied` with three outcomes:
   `Moved { effects }`, `Refused { reason }` and `Unchanged`. `Running` keeps the
   new state and shared data only on a move.
3. Writes the result back, then carries out the `effects`.

Build a `Running` from a state and the shared data, or from the state alone for a
machine that declares no shared data:

```rust
use state_graph::{Applied, Running};

mod light {
    use state_graph::machine;

    machine! {
        name: Light;
        refusals: "app.light";
        derive: Debug, Clone, PartialEq;

        states { Off, On }
        inputs { Flip }

        start: Off;
        final: [];

        transitions {
            Off + Flip => On;
            On  + Flip => Off;
        }
    }
}

mod counter {
    use state_graph::machine;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Flips(pub u32);

    machine! {
        name: Counted;
        refusals: "app.counted";
        derive: Debug, Clone, PartialEq;

        states { Idle, Done }
        inputs { Tick }
        shared: Flips;

        start: Idle;
        final: [Done];

        transitions {
            Idle + Tick => Done by count;
            Done + Tick => refused(finished);
        }
    }

    fn count(_s: &Idle, _i: &Tick, flips: &mut Flips) -> Result<IdleTick, IdleTickRefusal> {
        flips.0 += 1;
        Ok(IdleTick::Done(Done))
    }
}

// No shared data: `start` takes the state alone.
let mut light = Running::<light::Light>::start(light::State::Off(light::Off));
assert!(matches!(light.apply(&light::Input::Flip(light::Flip)), Applied::Moved { .. }));
assert_eq!(light.state(), &light::State::On(light::On));

// Shared data: `new` takes the state and the data.
use counter::*;
let mut run = Running::<Counted>::new(State::Idle(Idle), Flips(0));
assert!(matches!(run.apply(&Input::Tick(Tick)), Applied::Moved { .. }));
assert_eq!(run.shared(), &Flips(1));
```

`Running` owns the rule that a step either commits state and shared data
together or changes neither. Reactions (the code that turns a move into effects)
see a `Change`: the input, the old and new state, the old and new shared data.
`Machine::transition` is the stateless step for machines with no shared data and
no given facts. It is for tests and folds; consumer code goes through `Running`
so no step skips the shared data. Keep it out with a clippy entry (below).

The rule for what runs: a row whose answer is a state is a move, so reactions
run, even when it is the same state (a retry). A row whose answer is `unchanged`
is not a move, so they do not. To make a same-state row cause something, name
the state.

When to refuse and when to say `unchanged`: refuse an input that should not have
arrived, so the caller learns something went wrong (a coded error). Say
`unchanged` for an input that is a normal thing to receive and needs no action.
`unchanged("why")` alone is always the answer. With `|`, as in
`=> Showing | unchanged by update`, the function decides at run time, and a
function that changes shared data should do so only when it answers with the
state.

Refusals are coded errors. Map stored enums to states with exhaustive matches, so
a new stored value fails to compile. Reactions and effects are declared in the
`reactions` block and facts from outside in the `given` block (below).

### Machines that read the world

```ignore
machine! {
    ...
    given { open_items: usize }
    ...
}

fn close_items(change: &Change<'_>) -> Vec<CloseItems> {
    if change.given.open_items > 0 { vec![CloseItems] } else { vec![] }
}
fn outside_loose(s: &Outside, i: &Loose, given: &Given) -> Result<OutsideLoose, OutsideLooseRefusal> { .. }
```

`given` names facts the machine needs but does not own: the count of open items
the caller keeps, say.

- It generates `pub struct Given { pub open_items: usize }` and sets the machine's
  `Given` to it. Leaving a field out when building `Given { .. }` is rustc's own
  "missing field" error. `Given` has no `Default`, so nothing can be left out.
- `Given` always derives `Clone` and `PartialEq` (a router compares snapshots to see a
  change), plus whatever `derive:` lists. A field whose type lacks `Clone` or
  `PartialEq` is a type error.
- Row functions take `&Given` as their last parameter, after the shared data when
  there is any: `fn(&State, &Input, &mut Shared, &Given)`. A group function is
  `fn(&Input, &mut Shared, &Given)`. Rows without a function do not see it. A wrong
  number of parameters is one type error at the function name.
- Reactions read it as `change.given`. The snapshot rule: the caller builds one
  `Given` immediately before the step, and the same value goes to the row and to
  every reaction; a given fact never shows the effect of its own step.
- Start a machine with given facts and no shared data with `Running::start(state)`;
  the given facts come with each step.
- Step with `running.apply_with(&input, &given)`. `apply` exists only for machines
  with no given facts: on a machine that declares them it is rustc's E0599 "the method
  `apply` exists for struct `Running<..>`, but its trait bounds were not satisfied", and
  the two-argument `Machine::transition` is E0271. Both mean "supply the given
  facts".
- In generic code, build the value through an alias: `type G = <M as Machine>::Given;`
  then `G { open_items: 2 }` (the long form written inline is not accepted by rustc).
- Names inside `given` are unique, and the block is not empty.

### Reactions and effects

```ignore
machine! {
    ...
    shared: Books;
    reactions {
        close_items -> CloseItems;
        save_books -> SaveBooks;
    }
    ...
}

fn close_items(change: &Change<'_>) -> Vec<CloseItems> { .. }
```

- `reactions` goes after `shared` and before `start`. Each line names a function
  and the type of effect it returns. The function is `fn(&Change<'_>) -> Vec<T>`;
  a wrong signature is one type error at the function name.
- The macro makes `pub enum Effect { CloseItems(CloseItems), SaveBooks(SaveBooks) }`
  (one variant per line, named after the type, with the machine's `derive:`
  list) and `pub type Change<'a>`. Match on `Effect` exhaustively, so a new
  reaction is a compile error in every consumer that handles effects.
- Reactions run in the listed order, after a move, and their effects are joined
  in that order. A function and an effect type each appear on one line only.
  `Graph.reactions` and `Graph.effects` list the names in the same order.
- No `reactions` block means no effects.

### no_effects

A row that moves but should cause nothing can say so, after any `by f`:

```ignore
[Open, Shut] + Note => same by bump no_effects("a note only bumps the counter");
Open + Toggle => Shut no_effects("closing is silent");
```

- It marks every target of the row; a group marks one row per pair; `Row.no_effects`
  carries the reason. Reactions still run on a marked row: the mark is a promise
  the effects test checks.
- The reason must not be empty. It is a build error on a row that says
  `unchanged`, on a refusal-only row, on a row that never moves, and in a machine
  with no `reactions`.
- A reaction sees the whole change: `event`, `old`, `new`, `old_shared`,
  `new_shared`. For a move into an `except` state `new_shared` is `None` and
  `old_shared` is the value before the row.

### The effects file

Reaction bodies are plain Rust, so what a row causes is found by running them.
`state-graph-diagram` has a test helper that drives every sample state with every
sample input, one step each, and writes one line per row and target:

```ignore
let samples = Samples::<Gate>::new()
    .state("open_zero", State::Open(Open), Count { n: 0 })
    .state("shut_one", State::Shut(Shut), Count { n: 1 })
    .input("close", Input::Close(Close), NoGiven)
    .input("lock", Input::Lock(Lock), NoGiven);
EffectsFile::new(samples).assert_current("tests/gate.effects.txt");
```

```text
Open + Close -> Shut: ShutAnnounced
Shut + Reopen -> Open: OpenAnnounced
Open + Reopen: unchanged("already open")
Open + Note -> Open: (moved, no effects) no_effects("a note only bumps the counter")
Open + Lock: refused only
Shut + Lock -> Shut: (moved, no effects)
Shut + Lock -> Open: OpenAnnounced
```

Each line lists the combinations of effects that one step produced, separated by
` | `. Inside a combination the effects are in reaction order, each once. A
combination found by several samples appears once, and the order of the samples
does not matter. An effect a step returns twice is shown once, since the number often
depends on the sample. In the first line
below, some samples caused `Record` and `After`, others `Record` and `Complete`, and none
caused all three:

```text
Idle + Finish -> Done: Record, After | Record, Complete
Idle + Finish -> Done: (no effects) | Record
```

The second form is a row where some samples cause nothing: `(no effects)` comes
first. When no sample causes anything the line reads `(moved, no effects)`, with the
`no_effects` reason if the row has one.

The file shows only what the samples produced: two effects listed as alternatives may
still happen together for an input nobody sampled, so add a sample for each case that
matters.

A stale or missing file is rewritten and the test fails, as with the diagram.
The test also fails when:

- a row and target were not moved by any sample (a refused sample reaches
  nothing; a sample that came out `unchanged` reaches only the unchanged line);
- a row marked `no_effects` produced an effect in some sample;
- a moving row without the mark caused nothing in every sample (only checked when
  the machine lists reactions);
- a row that can answer `unchanged` was never seen doing so (it prints
  `S + I -> unchanged: sample + input, ...`, or `S + I -> unchanged, without Effect: ...`
  when a reaction would have produced `Effect` for a move);
- a sample came out `unchanged` but its function changed the shared working copy.

The effects test also guards `unchanged("why")` rows. For every sample that came out
unchanged it runs the reactions on a change where `new` is `old` and `new_shared`
is `old_shared`, and they must return nothing there; if one returns anything, the
test fails and names the reaction: the row should have named its state. A row that
says `unchanged("why")` and that no sample reached fails too. So such a row needs
samples that carry the data a reaction would react to (a tray with two open items,
not only an empty one).

A row whose function chooses `unchanged` at run time (`| unchanged by f`, in a group
or on its own) has already made that choice, so a reaction that looks only at the
event is no failure there. The row's line says what the reactions would have produced
for a move, so a reviewer sees it in the diff:

```text
Showing + Refresh -> unchanged, without ItemsFlushed: showing_0 + refresh
```

A row that no reaction would react to keeps the plain line
`Showing + Refresh -> unchanged: showing_0 + refresh`.

A reaction that looks only at the event and the old state must therefore check what
changed: the state, the shared data, or both. Checking the state alone would miss a
move that changes only shared data (a group function that answers `same`). With shared data and no
`except` states, `new_shared` is a `&Shared`:

```ignore
if change.old != change.new || change.old_shared != change.new_shared { .. }
```

When some states are listed in `except`, `new_shared` is an `Option<&Shared>`, so
compare it with `Some(change.old_shared) != change.new_shared`. The guard cannot see a
wrong `unchanged` answer when a reaction compares old and new; the list of unchanged
samples in the file shows it.

The file lists effect names, not what is inside them. A reaction that returns the
right effect with the wrong content leaves the file unchanged, so test the content
of effects in a separate test.

The shared data type needs `PartialEq` for the last check. The state needs no
`Clone`. The file shows only what the samples produced: a row that makes one
effect and lacks a second is not caught, and a mark is checked only on the samples.
Take samples from the machine's own tests; a state real use cannot reach can make
a row look reached.

### One machine with everything

```rust
use state_graph::{machine, Applied, Running};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tally {
    pub taps: u32,
    pub wipes: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Announce {
    pub taps: u32,
}

machine! {
    name: Lamp;
    refusals: "app.lamp";
    derive: Debug, Clone, PartialEq;

    states { Off, On, Broken }
    inputs { Tap, Wipe, Smash, Hum }
    shared: Tally except [Broken];
    given { max_taps: u32 }
    reactions { announce -> Announce; }

    start: Off;
    final: [Broken];

    transitions {
        // A row function decides between its targets and its refusals.
        Off + Tap => On | refused(worn_out) by tap_on;
        On + Tap => Off;
        // One function for several states that stay where they are.
        [Off, On] + Wipe => same | refused(too_dusty) by count_wipe
            no_effects("wiping only counts");
        [Off, On] + Smash => Broken;
        [Off, On] + Hum => unchanged("a hum changes nothing");
        Broken + [Tap, Wipe, Smash, Hum] => refused(broken);
    }
}

fn tap_on(
    _state: &Off,
    _input: &Tap,
    tally: &mut Tally,
    given: &Given,
) -> Result<OffTap, OffTapRefusal> {
    if tally.taps >= given.max_taps {
        return Err(OffTapRefusal::WornOut);
    }
    tally.taps += 1;
    Ok(OffTap::On(On))
}

fn count_wipe(_input: &Wipe, tally: &mut Tally, _given: &Given) -> Result<(), CountWipeRefusal> {
    if tally.wipes >= 1 {
        return Err(CountWipeRefusal::TooDusty);
    }
    tally.wipes += 1;
    Ok(())
}

// Runs after every move, with the whole change.
fn announce(change: &Change<'_>) -> Vec<Announce> {
    if change.old == change.new {
        return vec![];
    }
    vec![Announce { taps: change.old_shared.taps }]
}

let given = Given { max_taps: 1 };
let mut lamp = Running::<Lamp>::new(State::Off(Off), Tally::default());

let Applied::Moved { effects } = lamp.apply_with(&Input::Tap(Tap), &given) else {
    panic!("the first tap moves");
};
assert_eq!(effects, vec![Effect::Announce(Announce { taps: 0 })]);
assert!(matches!(lamp.apply_with(&Input::Hum(Hum), &given), Applied::Unchanged));
assert!(matches!(lamp.apply_with(&Input::Tap(Tap), &given), Applied::Moved { .. }));
// The lamp is off again and has used its one tap.
assert!(matches!(lamp.apply_with(&Input::Tap(Tap), &given), Applied::Refused { .. }));
// Wiping stays in the state and a reaction sees no change, so no effect.
let Applied::Moved { effects } = lamp.apply_with(&Input::Wipe(Wipe), &given) else {
    panic!("a wipe is a move");
};
assert!(effects.is_empty());
```

## Using it in a crate

- The consumer depends on `coded-error`, pinned by git rev and https URL, since
  the generated `Refusal` derives `CodedError`.
  The core crate is `#![no_std]` (it uses `alloc` for the fold helpers) with no
  outside dependency (only its own macro crate).
- `scripts/check.sh` builds the `state-graph` core crate for `thumbv7em-none-eabihf`
  to keep its `no_std` claim true. The step fails when that
  target is not installed (`rustup target add thumbv7em-none-eabihf`); the script
  installs nothing.
- The code `machine!` generates names only `core`, `alloc` and `state_graph`, and
  `coded-error` is `no_std` with `default-features = false`, so a `#![no_std]` crate
  with `extern crate alloc;` can use `machine!`. The test
  `state-graph/tests/no_std_consumer.rs` builds such a library
  (`state-graph/tests/no_std_consumer/`, one machine with every part, one with none)
  on the host and for `thumbv7em-none-eabihf`.
  The crate's `Cargo.toml` turns off `coded-error`'s default features, because the
  default one, `anyhow`, needs `std`. Use this rev of `coded-error` or a later one:

  ```toml
  [dependencies]
  state-graph = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<rev>" }
  coded-error = { git = "https://github.com/systematic-coder/coded-error.git", rev = "ad7215039514a765872e9fa9a98e3c1a29dc1e9e", default-features = false }
  ```

  Its `lib.rs` starts with `#![no_std]` and `extern crate alloc;`.
- `cargo test` in this repo builds that library for `thumbv7em-none-eabihf` too, so it
  fails when the target is not installed.
- Add a `clippy.toml` to keep clock and thread-local reads out of machine code:

  ```toml
  disallowed-methods = [
      "std::time::SystemTime::now",
      "std::time::Instant::now",
      "std::thread::LocalKey::with",
      { path = "state_graph::Machine::transition", reason = "step with Running::apply" },
  ]
  ```

  The last entry keeps `Machine::transition` out of consumer code. Allow it in
  tests with `#[allow(clippy::disallowed_methods)]`.

## Viewing a machine

`state-graph-diagram` writes a machine's `GRAPH` as an archeglyph `.diag.json`.

- `to_diag_json(Toggle::GRAPH)` returns the JSON text. States are elements. Each
  declared target is an edge labelled with its input. A refusal is a self-loop
  tagged `refused`, with its reasons in the label. An `unchanged` row is a
  self-loop tagged `unchanged` (the reason is in its label when the row gave
  one), with the id `<from>__<input>__unchanged`. Edge ids are
  `<from>__<input>__<target>`, so diffs line up.
- `assert_diagram_current::<Toggle>("tests/toggle.diag.json")` is a test helper.
  It compares the committed file byte for byte. If the file is missing or stale,
  it rewrites the file and the test fails. Commit the regenerated file with the
  machine change. Keep `*.diag.json` out of CRLF conversion (`.gitattributes`
  pins it to LF), since the comparison is byte for byte.

## Folding a batch

`fold_stop`, `fold_skip` and `settle` are plain loops around a step you already
have. They are not nesting and not a statechart, and `Machine` stays sealed.

Each input in a batch carries a tag of your choosing (a request id, a line
number). The tag comes back with the result, so you can tell which input moved
or was refused.

- `fold_stop(start, inputs, step)` feeds the inputs in order and stops at the
  first refusal. You get either the whole `Run` (the start state and each
  `Stepped { at, tag, new }`) or a `StoppedAt` with the position, tag, the state
  before that input and the reason. Use it when a half-applied batch is useless.
  `run.pairs()` yields `(old, tag, new)` for each step, which is what code that
  compares old and new wants.
- `fold_skip(start, inputs, step)` records a refused input as `Skipped` and goes
  on with the state as it was. Use it when inputs are independent and the odd
  refusal should not lose the rest. `at` is the index in the input sequence, so
  moved and skipped indices never collide.

```rust
use state_graph::{fold_skip, fold_stop, Step};

// A step that adds even numbers and refuses odd ones.
let add_even = |s: &u32, i: u32| {
    if i % 2 == 1 { Step::Refused("odd") } else { Step::Moved(s + i) }
};

let run = fold_stop(0, [("a", 2), ("b", 4)], add_even).unwrap();
assert_eq!(run.steps[1].new, 6);

let stopped = fold_stop(0, [("a", 2), ("b", 3)], add_even).unwrap_err();
assert_eq!((stopped.at, stopped.state), (1, 2));

let (run, skipped) = fold_skip(0, [("a", 2), ("b", 3), ("c", 4)], add_even);
assert_eq!(run.steps.len(), 2);
assert_eq!(skipped[0].at, 1);
```

`step` takes the state by reference and the input. A `machine!` machine plugs in as
`|s, i| Toggle::transition(s, &i)`. A step that answers `Step::Unchanged` keeps the
state, and the input is in neither list. Folds step the state only; a machine with
shared data is driven by a loop over `Running`.

### A keyed cascade

`settle(world, start, cap, visit)` handles a change that causes more changes.
It visits the smallest waiting key first. For each key it calls
`visit(world, &key)`, which returns the keys to look at next, or a refusal. The
follow-ups are keys, not inputs, because a later visit must be computed from the
state as it is then, not as it was when the follow-up was queued. A key is queued
only if it is not already waiting; one visited earlier can be queued again. The
world is whatever you pass in (`&mut W`); the library never looks inside it.

Every visit is listed in `order`, and refused keys in `refused`. At most `cap`
visits happen; if keys are still waiting then, you get `OverCap` naming the next
one, so a cycle ends instead of looping forever. `OverCap.cap` is that cap, which
equals the visits made, and `OverCap.key` is the smallest waiting key. Keys must
be `Ord` (and `Clone`), and `Ord` is the visit order: the smallest waiting key
goes first. Seed order does not matter.

The contract: a visit of key `k` may queue only keys greater than `k`. For a
dependency graph, give each key `(depth, id)`, where depth is the longest-path
depth from the roots. Then every dependent sorts after what it reads, and each
key is visited once, after all of its changed inputs. Breaking the contract is
not an error: the smaller key is simply visited again, so there are extra visits
and a key can run while an input is stale. A cycle always breaks it and ends in
`OverCap`.

```rust
use std::collections::BTreeMap;
use state_graph::settle;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
struct Key {
    depth: u32,
    id: u32,
}

// Edge (a, b) means b reads a. Depth is the longest path from a node with no
// inputs. A cycle has no depth, so it is refused here, before `settle` runs.
fn keys(edges: &[(u32, u32)]) -> Result<BTreeMap<u32, Key>, u32> {
    let mut ids: Vec<u32> = edges.iter().flat_map(|&(a, b)| [a, b]).collect();
    ids.sort();
    ids.dedup();
    let mut depth: BTreeMap<u32, u32> = ids.iter().map(|&i| (i, 0)).collect();
    for _ in 0..=ids.len() {
        let mut changed = false;
        for &(a, b) in edges {
            let want = depth[&a] + 1;
            if depth[&b] < want {
                depth.insert(b, want);
                changed = true;
            }
        }
        if !changed {
            return Ok(depth.into_iter().map(|(id, d)| (id, Key { depth: d, id })).collect());
        }
    }
    Err(ids[0])
}

let edges = [(1, 2), (1, 4), (2, 3), (3, 4)];
let key = keys(&edges).unwrap();
let mut world = ();
let out = settle(&mut world, [key[&1].clone()], 10, |_, k| {
    let next = edges.iter().filter(|e| e.0 == k.id).map(|e| key[&e.1].clone());
    Ok::<_, ()>(next.collect())
})
.unwrap();
let ids: Vec<u32> = out.order.iter().map(|k| k.id).collect();
assert_eq!(ids, vec![1, 2, 3, 4]);

assert!(keys(&[(1, 2), (2, 1)]).is_err());
```

## Non-goals

- The library returns effects from reactions but never carries them out. No
  logging, telemetry, clock or built-in machines and ids.
- No nesting or statecharts: independent parts are separate machines.
- No proto front end and no runtime interpreter.
