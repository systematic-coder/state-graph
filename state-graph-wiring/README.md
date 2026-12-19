# state-graph-wiring

Connects several `machine!` machines (see `state-graph`) in one program. A `machine!` says which
states one machine has and how it moves. This crate holds the rest: what starts a machine, what
it needs to live, who sends what to whom, and values worked out from several machines.

You write one struct for each machine, one app struct that lists them, one `impl Wired` for each
machine, and one function, the door, through which every event enters. The program owns the app,
runs each event to its end, and hands back a report of what changed. Nothing outside the program
can step a machine.

Most mistakes do not build, and the error says what to write. The ones that do build are listed
in [Before you write](#before-you-write).

## A small example

One kind of machine: a call that runs until it is finished.

```rust
use state_graph::NoShared;
use state_graph_wiring::*;

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Running, Done }
        inputs { Finish }
        start: Running;
        final: [Done];
        transitions {
            Running + Finish => Done;
            Done + Finish => refused(done);
        }
    }
}

// the id a call is known by
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);

// the struct that holds the machine, and the data beside it
#[derive(HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<call::Call>,
    title: String,
}

// the app: one field for each kind of machine
#[derive(Default, Wiring)]
struct App {
    calls: Machines<Call>,
}

// how a call lives in the app
impl Wired<App> for Call {
    type StartedBy = Outside; // an event from outside starts it
    type Needs = Nothing; // it reads no other machine
    fn lives_while(&self, (): ()) -> bool {
        matches!(self.machine().get().state(), call::State::Running(_))
    }
    // this machine has no reactions, so it has no effects
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

enum Event {
    Start(CallId, String),
    Finish(CallId),
}

// the door: every event enters here
impl Door for App {
    type Facts = ();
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
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Ignore("the call is over"),
            ),
        }
    }
}

let mut program = Program::<App>::new();
let report = program.send(&(), Event::Start(CallId(1), "one".into()));
assert_eq!(report.added::<Call>(), [CallId(1)]);
let call = program.app().calls.get(&CallId(1));
assert!(call.is_some_and(|call| call.title == "one"));

// the call moves to `Done`, `lives_while` says no, and the call is removed
let report = program.send(&(), Event::Finish(CallId(1)));
assert_eq!(report.moved::<Call>(), [CallId(1)]);
assert_eq!(report.removed::<Call>(), [CallId(1)]);

// a late message finds nobody, and the report says so
let report = program.send(&(), Event::Finish(CallId(1)));
assert_eq!(report.ignored::<Call>(), [(Some(CallId(1)), "the call is over")]);
```

## What you write, step by step

[The example, grown](#the-example-grown) has every step in one program. The comments there carry
the same numbers.

### 1. The dependencies

```toml
[dependencies]
state-graph = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<commit>" }
state-graph-wiring = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<commit>" }
# `machine!` writes paths into this crate, so it must be a dependency under this name
coded-error = { git = "https://github.com/systematic-coder/coded-error.git", rev = "ad7215039514a765872e9fa9a98e3c1a29dc1e9e", default-features = false }

[dev-dependencies]
# only for a picture of the wiring, see step 9
state-graph-diagram = { git = "https://github.com/systematic-coder/state-graph.git", rev = "<commit>" }
```

Use the same `<commit>` everywhere, and keep the names: the derives write
`::state_graph_wiring::..` paths. The crate is `#![no_std]` with `alloc`, and so is what its
derives write.

### 2. The machines

- Put each `machine!` in a module of its own. It writes `State`, `Input`, `Effect` and more into
  the module around it, so two in one module clash.
- Write `derive: Debug, Clone, PartialEq;`. Shared data, if any, needs `PartialEq` too.
- A wired machine needs no final state: `final: [];` is allowed, and the machine ends when
  `lives_while` says so.
- A machine with a `given` block cannot be wired, because nothing could supply the facts. Let the
  fact travel in the input.
- Shared data must not hold a `Cell`, a `RefCell` or a lock. Those change without a step, so the
  report would not show it, and a cloned program would share it.

### 3. The ids and the structs

- Write one id type for each kind of machine, so that ids cannot be mixed up. It must be
  `Ord + Clone + Debug + Send + Sync + 'static`. Two kinds of machine share an id type only when
  equal ids mean that they belong together, as a call and its approval do.
- The order of the id type is the order of everything: `Machines`, `values_of`, `each_changed`
  and `send::<Every<T>>` go by id. `#[derive(Ord)]` on `CallId(u32)` gives the order of the
  numbers; with a random id the order means nothing, so sort by a field of your own when you draw.
- Write `#[derive(HoldsMachine)]` and `#[machine(id = CallId)]` on a struct with exactly one field
  `Locked<..>`. Write the name `Locked` itself, not an alias. The struct takes no type parameters.
- A machine of which the program has only one can use `#[machine(id = ())]` and the id value `()`; no id type to invent.
- Other fields are the data beside the machine. A row of the machine does not see them.
- A `Locked` can be read and not stepped: `call.machine().get()` is the `Running` of
  `state-graph`, with `state()` and `shared()`. `machine()` comes from the trait `HoldsMachine`,
  so a module that calls it needs `use state_graph_wiring::*;`.

### 4. The app struct

Write `#[derive(Default, Wiring)]` on a struct with one field `Machines<T>` for each kind of
machine, and one field for each value (step 8). The field is what makes `T` exist in the app. The
app struct takes no type parameters and holds nothing else. To read a `Machines<T>`, use `get`,
`contains`, `iter` (pairs of id and struct), `len` and `is_empty`.

`HoldsMachine` and `Wiring` come from their derives only. An impl by hand is not supported: the
program relies on things that Rust cannot check there.

### 5. `impl Wired<App>` for each struct

**`type StartedBy`** is who creates the machine: `Outside` (the door), or the one machine type
whose effect does it.

**`type Needs`** is which machines it reads to know whether it goes on: `Nothing`, one word, or
two to four words in a tuple. [The table of words](#the-words-for-which-machine) lists them. When
a machine it needs is missing, it ends without being asked. `Every<T>` is never missing.

**`fn lives_while`** gets what `Needs` names and answers whether the machine goes on. It sees its
own machine through `self`. It does not get the id, so keep the id in the struct when the answer
depends on it. It may depend on nothing else: no clock and no cell, since nothing would ask it
again.

**`const MAY_OUTLIVE`** is only for a machine that another machine starts. Such a machine must have
its starter in `Needs`, as `SameId`, `Unique` or `Parent`, so that it ends with it. `Every` does
not count, and neither does needing something that itself needs the starter. When it should live
on, leave the starter out and write
`const MAY_OUTLIVE: Option<&'static str> = Some("why");`.

**`fn on_effect`** gets each effect of the machine, after it moved, and an outbox. Match every
effect, with no `_` arm, so that a new effect does not build until you handle it.

**`fn on_end`** is optional. It runs when the machine is already out of the app, and can send last
messages and emit. It has no `Needs` and starts nothing.

The needs of the machine types must not go in a circle, and a type cannot need its own type.

#### A parent

`Parent<T>` is for a machine that belongs to a machine with another id type, such as a timer to
its call. Put `Parent<Call>` in `Needs` and write `impl HasParent<Call> for Timer`, whose
`parent_id` gives the id of the call, or `None` for a timer that has no parent. `HasParent` alone,
without the word in `Needs`, does nothing.

- `lives_while` gets `Option<&Call>`. `None` means "has no parent", and only that: a timer whose
  call is gone has already ended.
- The program asks `parent_id` once, when the machine is added. An edit of the struct moves
  nothing. A restore asks again, so do not change the field in saved data.
- A machine has at most one parent of each type, and the parent is of another type.

### 6. `impl Door`

`Event` is what enters the app, `Out` is what the app hands back, and `door` turns one event into
starts, messages, edits and restores. It sees the event and the outbox, not the machines.
`Facts` is what the host knows that no machine holds (see "Facts from outside"); write `type Facts = ();`
when the app has none.

A start, `out.spawn::<T>(id, state, shared, make)`, takes the machine's start state, with any data
it carries (`job::State::Running(job::Running { kind })`). `shared` is the first shared data, or
`state_graph::NoShared` for a machine without any. `make` builds the struct around the `Locked` it
is given. A start runs no effect. To begin work at once, start
the machine and send its first input in the same door call: the message runs after the start, and
the effect of that move runs.

### 7. The program and the report

`Program::<App>::new()` is an empty program. Every call takes the facts first: `&()` when the app has
none. `program.send(&(), event)` runs one event,
`program.send_all(&(), events)` runs several, each after the one before has ended, and both give one
`Report`. To put several things in one round, handle them in one door call. `program.app()` is
for reading. A program can be cloned when the app struct can, and it and its reports can move to
another thread. The lists of a report are slices:

| list | items | what it says |
|---|---|---|
| `added::<T>()` | `T::Id` | started or restored |
| `restored::<T>()` | `T::Id` | restored (they are in `added` too) |
| `moved::<T>()` | `T::Id` | state or shared data differs after an input |
| `edited::<T>()` | `T::Id` | an `edit` ran on it, also one that changed nothing |
| `removed::<T>()` | `T::Id` | ended, in the order of removal |
| `refused::<T>()` | `(T::Id, Refused<R>)` | a refused input, with the machine's own `Refusal` (`R`, the enum its `machine!` wrote), or a refused start |
| `ignored::<T>()` | `(Option<T::Id>, &str)` | a message or an `edit` with `Gone::Ignore` that found nobody |
| `gone::<T>()` | `(Option<T::Id>, &dyn Code)` | a message or an `edit` with `Gone::Report` that found nobody |
| `broken::<T>()` | `Option<T::Id>` | a `send` that found nobody: the sender was started without what it needs, or the target started later in the same round |
| `each_changed::<C>()` | the id of `C::Of` | rows to draw again (step 8) |
| `all_refused()` | `RefusedEntry` | every refusal of the call, of every type, in the order they happened (below) |

In `ignored`, `gone` and `broken` the id is `None` for a message to `Unique` or `Parent` that found
nobody, and always there for `send_to` and `edit`. An input that the machine
answers with `unchanged` is in no list. A move to the same state runs its effects and is in
`moved` only when the state or the shared data differs.

A refusal is a `Refused<R>`: `Refused::Input(r)` holds the machine's own refusal, and
`RefusedOf<T>` names that type from the machine type `T`, so you do not have to name the enum `machine!` wrote (it may sit in a private module). `Refused::Start(why)` holds a `StartRefusal`. Match on it, as in
`if let Refused::Input(call::Refusal::Done) = refused`. Its `code()` (the trait `Code`) is the full
code: `app.call.done` for an input, and `wiring.start.<reason>` for a start. The codes of a start
are fixed, under the prefix `wiring.start`, which names this crate and cannot be mistaken for the
`refusals:` namespace of a machine unless an app picks `wiring.start` for its own.

To show or log the refusals of a call without naming a type, `report.all_refused()` gives a
`&[RefusedEntry]` in the order they happened. Each entry has `machine` (the struct's short name),
`id` (as `Debug` prints it) and `code` (the full code, such as `setup.screen.not_offered`), and
prints as `Call CallId(1): app.call.done`. The entries are text because the types differ; to act
on a refusal, match `refused::<T>()`.

A start can be refused with a `StartRefusal`:

| variant | code | why |
|---|---|---|
| `WrongStartState` | `wiring.start.wrong_start_state` | the state is not the machine's start state |
| `Duplicate` | `wiring.start.duplicate` | the id is taken |
| `OnlyOne` | `wiring.start.only_one` | there is a `T`, and something names `Unique<T>` |
| `ParentMissing` | `wiring.start.parent_missing` | the parent that `parent_id` names is not there |
| `NotItsStarter` | `wiring.start.not_its_starter` | the `SameId` or `Parent` it needs is of the starter's type, and is not the machine that sent the start |

The fields of a report are `out` (what was emitted, in order), `computed_changed` (step 8),
`steps` (how many queue items ran), `life_checks` (how often a machine was asked whether it
lives), and `stopped`, `dropped` and `not_run` (see
[When a round does not end](#when-a-round-does-not-end)).

**Saved machines** come back with `Program::restored(&(), |out| ..)`, which gives the program and a
report. Call `out.restore::<T>(id, value)` in it, in any order, with `Locked::at(state, shared)`
for the machine. A restore takes any state and runs no effect. A taken id or a second `Unique` is
still refused, and a machine whose need does not come back, or whose `lives_while` says no, ends at the end of that call. An event
at the door may restore too.

**Work outside the program**, such as a download, a listener or a timer, and data that goes with
it, such as a key pair or typed text, lives in an `Attached<App, T, V>`. The host keeps one next to
the program. It holds at most one `V` for each live machine of type `T`. After each call,
`attached.follow(&program, &report)` makes it match the app: it drops the value of each id in
`removed` and any value whose machine is not in the app, and hands back the ids in `added` that
are in the app and have no value. Start their work with whatever state of your own it needs, and
keep it with `put(&program, id, value)`; an id that needs no outside work is simply not put. Put
the cancel or the wipe in the `Drop` of `V`, and work stops with its machine. Read with `get`,
`get_mut`, `iter` and `iter_mut` (in id order) and `len`. `put` also takes data that arrives later,
and hands the value back when the machine is not there. `take(&id)` moves a value out, for example
from a job to its screen, and the `put` of another `Attached` takes it there. Whether a machine is
there is the program's to say: `program.machines::<T>().contains(&id)`, or the field. `Attached` prints and clones nothing, so a
secret can live in it. When the work has something to say, such as "time is up", the host sends an
event that names the id of that machine; a late answer is listed in `ignored`. Give every attempt
a new id, so that an answer to an old attempt cannot reach a new one.

### 8. Values worked out from the machines

A value is a fact that follows from the machines, such as how many calls are open. The program
keeps it, and only code outside the program reads it.

| | one value for the app | one value for each machine |
|---|---|---|
| use it for | a count, a title | the rows of a list |
| write | `impl Compute<App>` with `Reads`, `Out`, `compute(reads)` | `impl ComputeEach<App>` with `Of`, `Reads`, `Out`, `compute(id, reads)` |
| field in the app struct | `Computed<OpenCalls>` | `ComputedEach<Row>` |
| read it | `program.value::<OpenCalls>()` | `program.value_of::<Row>(&id)`, `None` only when the machine is not there, and `program.values_of::<Row>()` |
| what changed | `report.computed_changed`, by name | `report.each_changed::<Row>()`, by id |

- `Reads` is one word or two to four in a tuple, see
  [the table](#the-words-for-which-machine). `Out` must be
  `Clone + PartialEq + Debug + Send + Sync + 'static`.
- `compute` may depend on nothing but its arguments: no clock, no counter, no file.
- Values are worked out when the program is built and once at the end of each `send`, `send_all`
  or `restored` that added, moved, edited or removed a machine. A value that reads a value comes
  after it, and the rows come last. Values must not read each other in a circle.
- `computed_changed` and `each_changed` compare the end of the call with its start, so what
  changed and changed back is not listed. A machine added in the call that is still there is always
  in `each_changed`, also when its id was used before.
- Two values with the same short name are listed in `computed_changed` by their full path.

Everything is worked out from scratch each time, so nothing can be stale, and the cost is all rows
for every call that changes anything. With 1,000 calls in a release build, an event took about
0.3 ms with small rows and 0.5 ms with rows of 2,000 characters. Keep `Out` small. Collect what
comes in many small pieces, such as streamed text, and hand it over in one `send_all` for each
frame: 100 edits took about 26 ms one by one and 0.5 ms in one `send_all`.

### 9. The tests

- Send events and check the report. Check `removed` and `ignored` after every event.
- Test a view without a program: build the struct with `Locked::at(state, shared)` and call
  `Row::compute(&id, (&call, None))`. The same works for `call.lives_while(..)`. A `Machines<T>`
  with something in it comes only from a program, so test what reads `Every<T>` with
  `Program::restored`.
- Keep a picture of the wiring in a committed file, with
  `assert_file_current("tests/wiring.txt", &Program::<App>::picture().text())` from
  `state-graph-diagram`. It lists, from the types alone, each machine's id type, starter, `Needs`
  and `MAY_OUTLIVE`, the order of removal, and what each value reads. A changed file is rewritten
  and the test fails once, so a forgotten need shows as a line in the diff. It does not show what
  `lives_while` says, who sends what, or what any function does.

### When a struct comes from another crate

| what | in which crate |
|---|---|
| `#[derive(HoldsMachine)]` | the crate of the struct |
| `#[derive(Wiring)]`, `impl Door` | the crate of the app struct |
| `impl Wired<App> for T` | the crate of the app struct or of `T`; in practice the app's, so that `T` knows no app |
| `impl HasParent<P> for T` | the crate of `T` or of `P` |
| `impl Compute<App> for C`, `impl ComputeEach<App> for C` | the crate of the app struct or of `C` |

The fields of such a struct must be `pub`, or it needs a function that builds it, since `make` in
`spawn` builds it in the app's crate.

## The words for "which machine"

| word | which machine | in `Needs`, and what `lives_while` gets | in `Reads`, and what `compute` gets | in `send` | in `send_maybe` |
|---|---|---|---|---|---|
| `SameId<T>` | the `T` with my id; both have one id type | yes, `&T` | only in `ComputeEach`: bare for its own `Of`, `&T`; `MayBeMissing<SameId<T>>` for another type, `Option<&T>` | when it is in my `Needs` | when it is not in my `Needs` |
| `Unique<T>` | the one `T` of the app; a second is refused | yes, `&T` | `MayBeMissing<Unique<T>>`, `Option<&T>` | when it is in my `Needs` | when it is not in my `Needs`, but in the `Needs` or `Reads` of something |
| `Parent<T>` | the `T` that my `parent_id` names | yes, `Option<&T>` | no | no | when it is in my `Needs` |
| `Every<T>` | all `T`, possibly none | yes, `&Machines<T>` | yes, `&Machines<T>` | always | no |
| `Computed<C>` | no machine: the value `C` | no | yes, `&C::Out` | no | no |

`Nothing` in `Needs` gives `()`, and a tuple gives a tuple in the same order. `Facts` in `Needs`
gives `&A::Facts`, what the host gave with this call (see "Facts from outside"). The door and `on_end`
are no living machine: there `SameId` and `Parent` do not build, `send` takes only `Every`, and
`send_maybe` takes only `Unique`.

## Facts from outside

Some things a machine's life depends on are not machines: which window is on top, whether an
input mode is open. The host knows them. Give them to the app as a plain struct:

```rust,ignore
struct Cover { covered: bool }

impl Door for App {
    type Facts = Cover;
    // ..
}

impl Wired<App> for Question {
    type Needs = Facts;
    fn lives_while(&self, facts: &Cover) -> bool {
        !facts.covered
    }
    // ..
}
```

Every call takes them: `program.send(&facts, event)`, `send_all(&facts, events)`,
`Program::restored(&facts, ..)`, `audit(&facts)`. They are read in that call and never kept, so
there is no copy that can go stale, and a call cannot leave them out. A machine that writes `Facts`
in `Needs` is asked whether it lives after every call, because the facts may be different; one that
does not is not asked because of them. The app is not told when the host's facts change: after a
change, make a call. `program.settle(&facts)` is a call with no event, for that. Rows do not read
facts; an input carries what a row needs. `Facts` can stand in a tuple with the other words.

## The verbs

All are methods of the outbox. An outbox only collects. What it collected runs afterwards, in the
order you wrote it.

| verb | when to use it | where |
|---|---|---|
| `spawn::<T>(id, state, shared, make)` | a machine begins | where `T` says `StartedBy` |
| `send::<Word<T>>(input)` | the target cannot be missing: `Every<T>`, or what is in my `Needs` | everywhere |
| `send_maybe::<Word<T>>(input, gone)` | a word fits, and the machine may be missing | everywhere |
| `send_to::<T>(id, input, gone)` | you hold the id | everywhere |
| `edit::<T>(id, gone, change)` | the data beside a machine changes; the closure cannot change the machine | the door |
| `restore::<T>(id, value)` | a saved machine comes back | the door |
| `emit(out)` | the world outside has to know or do something | everywhere |

`gone` has no default. `Gone::Ignore("why")` is for what may well happen. `Gone::Report(&code)` is
for what the host has to act on: `code` is a value of your own type that implements `Code`, so
nobody compares text.

When an effect has to change data beside a machine, emit an output. The host answers with an event,
and the door edits.

## How a round runs

A round is one event, run to its end:

1. The door fills the queue.
2. The queue runs, first in, first out. What a message causes goes to the back, after everything
   that is already waiting. If two machines each tell every `B`, both machines move first, and then
   the `B`s do. Each effect gets an outbox of its own, in the order of the machine's reactions.
   A `send` picks its machines when it is reached, not when it is written, so `Every<T>` includes
   a `T` whose start waited before it. The messages it turns into run next, before anything
   written after it.
3. When the queue is empty, the sweep asks `lives_while` of each machine that is new, changed, or
   has a need that changed. It ends those that say no or miss a need.
4. The ending machines are removed: first the types that need others, and within a type the higher
   id first. A child goes before its parent. Each `on_end` runs right after its removal. While the
   sweep asks, an ending machine is already gone for the others, so what depends on it ends in the
   same sweep.
5. When `on_end` sent something, it goes on at 2. Otherwise the round is over.

After the last round of the call, the values are worked out. Asking is not limited by
`cap_steps`, and a change of something that 10,000 machines need asks all 10,000. Keep
`lives_while` cheap, and `Every` in `Needs` rare.

## Before you write

These rules are easy to get wrong, and the program builds all the same.

- **`lives_while` is asked only at the end of a round**, and sees the states at that moment. A
  state that is entered and left within one round goes unseen. If passing through must have a
  result, give that move an effect. For the same reason a message still reaches a machine that
  will end in this round.
- **A new machine is asked at the end of the round it starts in.** When its `lives_while` waits for
  something, such as a child or a count in `Every`, start that in the same door call. The next
  event of a `send_all` is too late: the machine has ended by then.
- **The id and the place of an ending machine are free only after the round.** A start in the same
  round is refused with `duplicate`, or with `only_one` for a `Unique`, and then the old machine
  ends too. Let the next event start the new one.
- **`true` in `lives_while` means for ever**, or for as long as what it needs is there. A machine
  does not end because it reached a final state: read the state and say so.
- **`Unique<T>` is only for what the whole app has one of**, such as a session. It is met by any
  `T`, whatever its id, and one mention anywhere makes the app refuse a second `T`. For "the one I
  belong to" use `SameId` or `Parent`.
- **What a row decides on goes in the state or the shared data.** A row sees neither the data
  beside its machine nor another machine. A fact from another machine arrives as the data of an
  input that the other machine's effect sends.
- **A fact from outside travels in the event.** The door does not see the machines, so the host
  reads the fact just before `send`, and the door puts it in the input. In one `send_all` all
  events carry facts from before the first one ran. When an earlier event could change the fact,
  use one `send` for each.
- **An `unchanged` row runs no reactions and drops what its function wrote to the shared data.**
  Do not use a field of the shared data as a message to a reaction (a `told` field, say): it is
  gone when the row answers `unchanged`. Let the reaction read `change.old`, `change.new` and
  `change.event`.
- **A fact from outside is one input**, carried in the event, never a second input that says the
  same thing.
- **Work outside the program is a machine of its own**, a timer too, and the host sends "time is
  up" to its id. Data and work outside the program for each machine go in an `Attached`, never in a
  machine and never in a second map of your own: that map is the one that gets out of step.
- **`PartialEq` must compare everything** in the state, the shared data and a value's `Out`. When
  two sides count as equal, nothing is reported, no `lives_while` is asked and no value is worked
  out.
- **A list erases first and then draws**: first the ids in `removed`, then those in
  `each_changed`. An id that was used again in the call is in both, and its row is there. After
  `restored`, draw `values_of` once.
- **In tests, check `removed` and `ignored` after every event.** A wrong `lives_while` shows only
  there: a machine that ended too early, and messages that find nobody.
- **An id is not a ticket.** It is free again once its machine is removed, and a late message
  reaches whoever has it then. Use ids that never come back, such as a counter.
- **Keep secrets out** of events, inputs, outputs, ids, states and shared data: a report prints
  them.

## The example, grown

The call from above, with a turn that starts calls, an approval for each call, a timer, and a
screen. The numbers are those of the steps.

```rust
use state_graph::{NoEffect, NoShared};
use state_graph_wiring::*;
use std::collections::BTreeMap;

// ---- 2. the machines ----

mod turn {
    state_graph::machine! {
        name: Turn;
        refusals: "app.turn";
        derive: Debug, Clone, PartialEq;
        states { Working, Closed }
        inputs { Ask { call: u32, title: String }, AllowAll, Close }
        reactions {
            start_call -> StartCall;
            allow_calls -> AllowCalls;
        }
        start: Working;
        final: [Closed];
        transitions {
            Working + [Ask, AllowAll] => same;
            Working + Close => Closed;
            Closed + [Ask, AllowAll] => refused(closed);
            Closed + Close => unchanged("already closed");
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct StartCall {
        pub call: u32,
        pub title: String,
    }
    fn start_call(change: &Change<'_>) -> Vec<StartCall> {
        match change.event {
            Input::Ask(ask) => vec![StartCall { call: ask.call, title: ask.title.clone() }],
            Input::AllowAll(_) | Input::Close(_) => vec![],
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct AllowCalls;
    fn allow_calls(change: &Change<'_>) -> Vec<AllowCalls> {
        match change.event {
            Input::AllowAll(_) => vec![AllowCalls],
            Input::Ask(_) | Input::Close(_) => vec![],
        }
    }
}

mod call {
    state_graph::machine! {
        name: Call;
        refusals: "app.call";
        derive: Debug, Clone, PartialEq;
        states { Asking, Running, Done }
        inputs { Allow, Finish, TimeUp }
        start: Asking;
        final: [Done];
        transitions {
            Asking + Allow => Running;
            Asking + Finish => refused(not_allowed);
            Running + Allow => unchanged("already allowed");
            Running + Finish => Done;
            [Asking, Running] + TimeUp => Done;
            Done + [Allow, Finish, TimeUp] => refused(done);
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

mod timer {
    state_graph::machine! {
        name: Timer;
        refusals: "app.timer";
        derive: Debug, Clone, PartialEq;
        states { Waiting, Over }
        inputs { TimeIsUp }
        reactions { ring -> Ring; }
        start: Waiting;
        final: [Over];
        transitions {
            Waiting + TimeIsUp => Over;
            Over + TimeIsUp => unchanged("already over");
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct Ring;
    fn ring(_: &Change<'_>) -> Vec<Ring> {
        vec![Ring]
    }
}

// ---- 3. the ids and the structs ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TurnId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CallId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TimerId(u32);

#[derive(HoldsMachine)]
#[machine(id = TurnId)]
struct Turn {
    machine: Locked<turn::Turn>,
}

#[derive(HoldsMachine)]
#[machine(id = CallId)]
struct Call {
    machine: Locked<call::Call>,
    title: String,
}

// the id type of `Call`, because an approval belongs to the call with the same id
#[derive(HoldsMachine)]
#[machine(id = CallId)]
struct Approval {
    machine: Locked<approval::Approval>,
}

// work outside the program: the host runs a clock for each timer that lives
#[derive(HoldsMachine)]
#[machine(id = TimerId)]
struct Timer {
    machine: Locked<timer::Timer>,
    call: CallId,
}

// ---- 4. the app struct ----

#[derive(Default, Wiring)]
struct App {
    turns: Machines<Turn>,
    calls: Machines<Call>,
    approvals: Machines<Approval>,
    timers: Machines<Timer>,
    open: Computed<OpenCalls>,
    headline: Computed<Headline>,
    rows: ComputedEach<Row>,
}

// ---- 5. how each machine lives in the app ----

impl Wired<App> for Turn {
    type StartedBy = Outside;
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        matches!(self.machine().get().state(), turn::State::Working(_))
    }
    fn on_effect(&self, _: &TurnId, out: &mut Outbox<App, Self>, effect: turn::Effect) {
        match effect {
            // allowed here because `Call` and `Approval` say `StartedBy = Turn`
            turn::Effect::StartCall(turn::StartCall { call, title }) => {
                let id = CallId(call);
                out.spawn::<Call>(id, call::State::Asking(call::Asking), NoShared, move |machine| {
                    Call { machine, title }
                });
                out.spawn::<Approval>(
                    id,
                    approval::State::Waiting(approval::Waiting),
                    NoShared,
                    |machine| Approval { machine },
                );
            }
            turn::Effect::AllowCalls(_) => {
                out.send::<Every<Call>>(call::Input::Allow(call::Allow));
            }
        }
    }
}

impl Wired<App> for Call {
    type StartedBy = Turn;
    // the starter: a call ends with its turn, and a second turn is refused
    type Needs = Unique<Turn>;
    fn lives_while(&self, _turn: &Turn) -> bool {
        !matches!(self.machine().get().state(), call::State::Done(_))
    }
    fn on_effect(&self, _: &CallId, _: &mut Outbox<App, Self>, effect: NoEffect) {
        match effect {}
    }
    fn on_end(&self, id: &CallId, out: &mut Outbox<App, Nothing>) {
        let done = matches!(self.machine().get().state(), call::State::Done(_));
        out.emit(if done { Out::Done(*id) } else { Out::Cancelled(*id) });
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
            // `SameId<Call>` is in `Needs`, so `send`
            approval::Effect::AllowCall(_) => {
                out.send::<SameId<Call>>(call::Input::Allow(call::Allow));
            }
        }
    }
}

impl HasParent<Call> for Timer {
    fn parent_id(&self) -> Option<CallId> {
        Some(self.call)
    }
}

impl Wired<App> for Timer {
    type StartedBy = Outside;
    type Needs = Parent<Call>;
    fn lives_while(&self, call: Option<&Call>) -> bool {
        call.is_some() && matches!(self.machine().get().state(), timer::State::Waiting(_))
    }
    fn on_effect(&self, _: &TimerId, out: &mut Outbox<App, Self>, effect: timer::Effect) {
        match effect {
            timer::Effect::Ring(_) => out.send_maybe::<Parent<Call>>(
                call::Input::TimeUp(call::TimeUp),
                Gone::Ignore("the call is over"),
            ),
        }
    }
}

// ---- 6. the door ----

enum Event {
    Open(TurnId),
    Ask(TurnId, u32, String),
    AllowAll(TurnId),
    Yes(CallId),
    Rename(CallId, String),
    Finish(CallId),
    Watch(TimerId, CallId),
    TimeIsUp(TimerId),
    Close(TurnId),
}

#[derive(Debug, PartialEq)]
enum Out {
    Done(CallId),
    Cancelled(CallId),
}

// a value the host acts on when a message finds nobody
#[derive(Debug)]
struct NoSuchCall;
impl Code for NoSuchCall {
    fn code(&self) -> &'static str {
        "app.no_such_call"
    }
}

impl Door for App {
    type Facts = ();
    type Event = Event;
    type Out = Out;
    fn door(out: &mut Outbox<App, Outside>, event: Event) {
        let no_turn = Gone::Ignore("the turn is over");
        match event {
            Event::Open(id) => out.spawn::<Turn>(
                id,
                turn::State::Working(turn::Working),
                NoShared,
                |machine| Turn { machine },
            ),
            Event::Ask(id, call, title) => {
                out.send_to::<Turn>(id, turn::Input::Ask(turn::Ask { call, title }), no_turn);
            }
            Event::AllowAll(id) => {
                out.send_to::<Turn>(id, turn::Input::AllowAll(turn::AllowAll), no_turn);
            }
            Event::Yes(id) => out.send_to::<Approval>(
                id,
                approval::Input::Yes(approval::Yes),
                Gone::Ignore("nothing to approve"),
            ),
            Event::Rename(id, title) => {
                out.edit::<Call>(id, Gone::Report(&NoSuchCall), move |call| call.title = title);
            }
            Event::Finish(id) => out.send_to::<Call>(
                id,
                call::Input::Finish(call::Finish),
                Gone::Report(&NoSuchCall),
            ),
            Event::Watch(id, call) => out.spawn::<Timer>(
                id,
                timer::State::Waiting(timer::Waiting),
                NoShared,
                move |machine| Timer { machine, call },
            ),
            Event::TimeIsUp(id) => out.send_to::<Timer>(
                id,
                timer::Input::TimeIsUp(timer::TimeIsUp),
                Gone::Ignore("the timer was stopped"),
            ),
            Event::Close(id) => {
                out.send_to::<Turn>(id, turn::Input::Close(turn::Close), no_turn);
            }
        }
    }
}

// ---- 7. the host: it runs the clocks and draws the screen, by what each report says ----

// the work of a timer; it lives exactly as long as its timer
struct Clock {
    call: CallId,
}

impl Drop for Clock {
    fn drop(&mut self) {
        STOPPED.with(|stopped| stopped.borrow_mut().push(self.call)); // a real host stops the clock here
    }
}

thread_local! {
    static STOPPED: std::cell::RefCell<Vec<CallId>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[derive(Default)]
struct Host {
    program: Program<App>,
    clocks: Attached<App, Timer, Clock>,
    screen: BTreeMap<CallId, String>,
}

impl Host {
    fn send(&mut self, event: Event) -> Report<App> {
        let report = self.program.send(&(), event);
        // dropping a `Clock` stops it; a real host starts a thread or a timer here
        for id in self.clocks.follow(&self.program, &report) {
            if let Some(timer) = self.program.app().timers.get(&id) {
                let clock = Clock { call: timer.call };
                let _ = self.clocks.put(&self.program, id, clock);
            }
        }
        // erase first, then draw
        for id in report.removed::<Call>() {
            self.screen.remove(id);
        }
        for id in report.each_changed::<Row>() {
            if let Some(row) = self.program.value_of::<Row>(id) {
                self.screen.insert(*id, row.clone());
            }
        }
        report
    }
}

// ---- 8. the values ----

struct OpenCalls;
impl Compute<App> for OpenCalls {
    type Reads = Every<Call>;
    type Out = usize;
    fn compute(calls: &Machines<Call>) -> usize {
        calls.len()
    }
}

struct Headline;
impl Compute<App> for Headline {
    type Reads = (Computed<OpenCalls>, MayBeMissing<Unique<Turn>>);
    type Out = String;
    fn compute((open, turn): (&usize, Option<&Turn>)) -> String {
        match turn {
            Some(_) => format!("{open} open"),
            None => "no turn".into(),
        }
    }
}

struct Row;
impl ComputeEach<App> for Row {
    type Of = Call;
    type Reads = (SameId<Call>, MayBeMissing<SameId<Approval>>);
    type Out = String;
    fn compute(id: &CallId, (call, approval): (&Call, Option<&Approval>)) -> String {
        let asks = if approval.is_some() { " (approve?)" } else { "" };
        format!("{} {}{asks}", id.0, call.title)
    }
}

// ---- 9. the tests; in a project each of these is a `#[test]` ----

fn a_yes_lets_the_call_run_and_ends_the_approval() {
    let mut host = Host::default();
    let _ = host.send(Event::Open(TurnId(1)));
    let report = host.send(Event::Ask(TurnId(1), 7, "seven".into()));
    assert_eq!(report.added::<Approval>(), [CallId(7)]);
    assert!(report.removed::<Approval>().is_empty());
    // the turn moved to the same state: its effect ran, and it is not in `moved`
    assert!(report.moved::<Turn>().is_empty());
    assert_eq!(report.computed_changed, ["OpenCalls", "Headline"]);
    assert_eq!(host.program.value::<Headline>(), "1 open");
    assert_eq!(host.screen[&CallId(7)], "7 seven (approve?)");

    let report = host.send(Event::Yes(CallId(7)));
    assert_eq!(report.moved::<Call>(), [CallId(7)]);
    assert_eq!(report.removed::<Approval>(), [CallId(7)]);
    assert_eq!(host.screen[&CallId(7)], "7 seven");

    let report = host.send(Event::Finish(CallId(7)));
    assert_eq!(report.removed::<Call>(), [CallId(7)]);
    assert_eq!(report.out, [Out::Done(CallId(7))]);
    assert!(host.screen.is_empty());

    let report = host.send(Event::Finish(CallId(7)));
    assert_eq!(report.gone::<Call>()[0].1.code(), "app.no_such_call");
}

fn the_end_of_the_turn_ends_everything_that_needs_it() {
    let mut host = Host::default();
    let _ = host.send(Event::Open(TurnId(1)));
    let _ = host.send(Event::Ask(TurnId(1), 7, "seven".into()));
    let _ = host.send(Event::Watch(TimerId(1), CallId(7)));
    assert!(host.clocks.get(&TimerId(1)).is_some_and(|clock| clock.call == CallId(7)));

    // a second turn is refused, because `Unique<Turn>` is needed
    let report = host.send(Event::Open(TurnId(2)));
    assert_eq!(report.refused::<Turn>(), [(TurnId(2), Refused::Start(StartRefusal::OnlyOne))]);

    let report = host.send(Event::Close(TurnId(1)));
    assert_eq!(report.removed::<Timer>(), [TimerId(1)]);
    assert_eq!(report.removed::<Approval>(), [CallId(7)]);
    assert_eq!(report.removed::<Call>(), [CallId(7)]);
    assert_eq!(report.out, [Out::Cancelled(CallId(7))]);
    assert!(host.clocks.is_empty());
    assert_eq!(STOPPED.with(|stopped| stopped.borrow().clone()), [CallId(7)]);

    // a clock that rings late finds nobody
    let report = host.send(Event::TimeIsUp(TimerId(1)));
    assert_eq!(report.ignored::<Timer>(), [(Some(TimerId(1)), "the timer was stopped")]);
}

fn a_timer_ends_its_call_and_no_other() {
    // saved machines, in any state
    let (mut program, report) = Program::<App>::restored(&(), |out| {
        let working = Locked::at(turn::State::Working(turn::Working), NoShared);
        out.restore::<Turn>(TurnId(1), Turn { machine: working });
        for id in [7, 8] {
            let running = Locked::at(call::State::Running(call::Running), NoShared);
            out.restore::<Call>(CallId(id), Call { machine: running, title: "saved".into() });
        }
    });
    assert_eq!(report.restored::<Call>(), [CallId(7), CallId(8)]);
    assert!(report.removed::<Call>().is_empty());
    assert_eq!(program.value::<OpenCalls>(), &2);

    let report = program.send_all(&(), [
        Event::Rename(CallId(8), "eight".into()),
        Event::AllowAll(TurnId(1)), // both calls answer `unchanged`
        Event::Watch(TimerId(1), CallId(7)),
        Event::TimeIsUp(TimerId(1)),
    ]);
    assert_eq!(report.edited::<Call>(), [CallId(8)]);
    assert_eq!(report.removed::<Call>(), [CallId(7)]);
    assert_eq!(report.removed::<Timer>(), [TimerId(1)]);
    assert_eq!(report.each_changed::<Row>(), [CallId(8)]);
}

fn a_row_without_a_program() {
    let asking = Locked::at(call::State::Asking(call::Asking), NoShared);
    let call = Call { machine: asking, title: "seven".into() };
    assert_eq!(Row::compute(&CallId(7), (&call, None)), "7 seven");
}

fn the_picture_is_current() {
    let text = Program::<App>::picture().text();
    // with `state-graph-diagram`: assert_file_current("tests/wiring.txt", &text);
    assert!(text.contains("Approval"));
}

a_yes_lets_the_call_run_and_ends_the_approval();
the_end_of_the_turn_ends_everything_that_needs_it();
a_timer_ends_its_call_and_no_other();
a_row_without_a_program();
the_picture_is_current();
```

## When a round does not end

Machines that answer each other, or types that start each other, can go on for ever. Three limits
stop such a round. Each is a method of the program, holds for all later rounds, and counts from
the start of a round.

| limit | default | counts |
|---|---|---|
| `cap_repeats(n)` | 1,000 | how often one machine sends one input, by its name and not its data, to one machine; the door is not counted |
| `cap_spawns(n)` | 10,000 | how many starts of one type are tried, those of the door and the refused ones too, but not those with a wrong start state; restores are not counted |
| `cap_steps(n)` | 1,000,000 | how many items machines add to the queue, with each message a `send` turns into; what the door adds is not counted |

A small loop meets one of the first two, and a crowd in which all tell all meets `cap_steps`. The
report then has:

- `stopped`: one sentence that names the limit and who hit it, such as
  `cap_repeats: Latch LatchId(2) got Poke 1000 times from Latch LatchId(1)`.
- `dropped`: how many waiting items were thrown away, with what `on_end` sends in the last sweep.
- `not_run`: the events of a `send_all` after the one that stopped, in order.

Nothing is rolled back. The item that hit the limit did not happen, one last sweep removes what no
longer lives, the values are worked out, and the program can be used. The event that stopped is
partly done and is not in `not_run`, so it needs a look of its own. A stop is nearly always a
mistake in the wiring: break the loop that the sentence names, and then
`send_all(report.not_run)` runs the rest. Raise a limit only when the load is real.

## After a panic

A panic in your own code inside a call, when the caller catches it, leaves the program half-done.
Throw that program away and build one with `Program::restored` from what was saved.

## All public names

| name | what it is |
|---|---|
| `HoldsMachine` | derive, and trait, of a struct that holds a machine; gives `machine()` |
| `Locked` | the machine in such a struct; `get` reads it, `Locked::at` builds one |
| `HasParent` | trait that says which machine is the parent |
| `Wiring` | derive of the app struct |
| `Machines` | field of the app struct: all machines of one type |
| `Attached` | what the host keeps next to the program: one outside value for each live machine of a type |
| `HasMachines` | trait of every app struct with a `Machines<T>` field: the bound for code generic over `T`, with `program.machines::<T>()` |
| `Wired` | trait that says how a machine lives in the app |
| `Outside` | "the door", as `StartedBy` and as the sender in the door's outbox |
| `Nothing` | "needs nothing", and the sender in the outbox of `on_end` |
| `SameId` | word: the machine with my id |
| `Unique` | word: the one machine of its type |
| `Parent` | word: the machine I belong to |
| `Every` | word: all machines of a type |
| `Door` | trait of the app struct: how events enter, and what leaves |
| `Facts` | word: what the host gave with this call, read in `Needs` |
| `Outbox` | what the verbs are called on |
| `Gone` | what happens when a message finds nobody |
| `Code` | trait of a value for `Gone::Report` |
| `Program` | the running app; a clone goes on by itself, with its own values |
| `Report` | what one call did |
| `RefusedEntry` | one line of `report.all_refused()`: type, id and full code |
| `Refused` | a refusal of one machine type: an input it refused, or a refused start |
| `RefusedOf` | `Refused<R>` of a machine type `T`, so its own refusal enum need not be named |
| `StartRefusal` | why a start was refused |
| `Compute` | trait of a value for the whole app |
| `Computed` | its field in the app struct, and the word to read it |
| `ComputeEach` | trait of a value for each machine of a type |
| `ComputedEach` | its field in the app struct |
| `MayBeMissing` | written around a word in `Reads` that may find no machine |
| `picture` | module of the type that `Program::picture()` gives |

## When the error is rustc's own

Read the first error first; the others often follow from it.

| what rustc says | what went wrong | what to write |
|---|---|---|
| ``cannot find type `CallId` `` at `#[machine(id = CallId)]` | the id type does not exist; do not take the struct that rustc suggests | `struct CallId(u32);` with the derives from step 3 |
| `` the trait bound `CallId: Ord` is not satisfied `` | the id type lacks a derive | `#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]` |
| `` `new` exists for struct `Program<App>`, but its trait bounds were not satisfied `` | the app struct has no `Default` | `#[derive(Default, Wiring)]` |
| ``can't compare `Books` with `Books` `` at `Locked<..>` | shared data has no `PartialEq` | `#[derive(Clone, Debug, PartialEq)]` on it |
| `` `State` `` or `` `Input` `` has no `Clone`, `Debug` or `PartialEq` | the machine has no derives | `derive: Debug, Clone, PartialEq;` in `machine!` |
| ``type mismatch resolving `<.. as Machine>::Given == NoGiven` `` | the machine has a `given` block | take it out, and let the fact travel in the input |
| `` non-exhaustive patterns: `Effect::..` not covered `` | `on_effect` forgets an effect | an arm for it, and no `_` arm |
| ``expected `call::Input`, found `turn::Input` `` | the input is for another machine | an input from the module of the machine you send to |
| ``expected `Input`, found `Close` `` | the input struct without its enum | `call::Input::Finish(call::Finish)` |
| ``no method named `apply` found for struct `Locked` ``, or `cannot borrow data in a & reference as mutable` | code outside the program steps a machine | an event at the door, and `send_to` there |
| ``no method named `machine` found`` | the trait is not in scope | `use state_graph_wiring::*;` |
| ``expected `Computed<..>`, found a different `Computed<..>` `` | the field has a type of your own with that name | the `Computed` of this crate |
