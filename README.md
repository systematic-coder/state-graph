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

A second `Tap` while `TurningOn` gives `Step::Refused(Refusal::Busy)`, whose code
is `app.toggle.busy`. A refusal carries only its reason: the caller still holds the
state, so a refusal cannot change it.

## Declaring a machine

- `states` and `inputs` list the names. Either may carry data:
  `Sending { text: String, request: u64 }`, `Answer { request: u64 }`.
- `transitions` has one row per (state, input) pair. A row names its targets
  (`=> A` or `=> A | B`), its refusals (`=> refused(reason)`), and optionally a
  row function (`by f`).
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
"all" and no "rest". A grouped row has no `by` function and exactly one result,
either `refused(reason)` or one target. A `by` function or several results gives
a build error that tells you to write those rows one by one. A target that holds
data needs a function, so a group that names one gets the usual
"row needs a function" error.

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

- It takes the old state and the input by reference. To build a target from state
  data, clone what it needs.
- It returns one of the row's declared targets, or one of its declared refusals.
  A refusal returns only the reason, so it cannot change anything. A function
  that hands the state back does not compile: the generated code binds each row
  function to a typed function pointer, so a wrong signature is one type error at
  the function's name in the table.
- It sees only the state and the input. A value to compare against must be a
  field of one of them.
- It must not read a clock, a global or a thread-local. Rust cannot stop that,
  so lint for it (see below).

### Names

- Each `machine!` call generates `State`, `Input`, `Refusal` and one struct per
  state and input, so put each machine in its own module.
- Refusal codes come from the machine's `refusals:` namespace, such as
  `"app.toggle"`. It needs two or more dot-separated segments of
  `[a-z][a-z0-9_]*`. Each reason adds one more segment.
- Do not name a state or input `State`, `Input`, `Effect`, `Change`, `Shared`,
  `Given`, `Refusal`, `Step`, `Machine`, `Unchanged`, `same` or `unchanged`.
- The `GRAPH` constant keeps field and function text as the raw tokens you wrote.
  `Vec<u8>` appears as `Vec < u8 >`, and `a::b` as `a :: b`.

## The consumer pattern

The library computes the next state and nothing else. The consumer:

1. Reads the relevant fields of its stored record into the machine's thin state.
2. Calls `transition(&state, &input)`.
3. Writes the result back. After a `Moved` step it may also write fields that
   came from the input.
4. Derives commands with its own pure `actions(old, new)`. It sees only the two
   states, never the input, so commands follow from what changed: "entered
   `TurningOn`, so save"; "left `Sending` with request 7, so cancel request 7".

Anything tied to an input itself (log this tap, which way a turn ended) must be
in the state before `actions` can see it. Refusals are coded errors. Map stored
enums to states with exhaustive matches, so a new stored value fails to compile.

## Using it in a crate

- The consumer depends on `coded-error`, pinned by git rev and https URL, since
  the generated `Refusal` derives `CodedError`. The consumer also links `std`.
  The core crate is `#![no_std]` (it uses `alloc` for the fold helpers) with no
  outside dependency (only its own macro crate).
- Add a `clippy.toml` to keep clock and thread-local reads out of machine code:

  ```toml
  disallowed-methods = [
      "std::time::SystemTime::now",
      "std::time::Instant::now",
      "std::thread::LocalKey::with",
  ]
  ```

## Viewing a machine

`state-graph-diagram` writes a machine's `GRAPH` as an archeglyph `.diag.json`.

- `to_diag_json(Toggle::GRAPH)` returns the JSON text. States are elements. Each
  declared target is an edge labelled with its input. A refusal is a self-loop
  tagged `refused`, with its reasons in the label. Edge ids are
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
  `run.pairs()` yields `(old, tag, new)` for each step, which is what `actions`
  wants.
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

- No effects, logging, telemetry, clock or built-in machines and ids.
- No nesting or statecharts: independent parts are separate machines.
- No proto front end and no runtime interpreter.
