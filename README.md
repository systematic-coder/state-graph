# state-graph

A Rust library for declaring a state machine once and getting a pure function
that computes the next state.

Most UIs and services are state machines that nobody declared. Once a toggle
saves to a server it has more states (`TurningOn`) and inputs people forget to
handle (a tap while `TurningOn`), and the slower reply wins. Here you declare
the states, the inputs and one row per (state, input) pair. The `machine!` macro
turns that table into types and a `transition(state, input)` function. A missing
pair is a compile error. A refused input hands the state back with a coded reason;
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

let step = Toggle::transition(State::Off(Off), Input::Tap(Tap));
assert_eq!(step, Step::Moved(State::TurningOn(TurningOn)));
```

A second `Tap` while `TurningOn` gives `Step::Refused(State::TurningOn(..),
Refusal::Busy)`, whose code is `app.toggle.busy`.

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

### Row functions

A row whose only target is a unit state (no data) needs no function. Every other
row that can move names one. This fragment relies on the `Sending` and `Answer`
types of a larger machine, so it is not compiled:

```ignore
fn matches_request(
    s: Sending,
    i: &Answer,
) -> Result<SendingAnswer, (Sending, SendingAnswerRefusal)> {
    if i.request == s.request {
        Ok(SendingAnswer::Answered(Answered { request: s.request }))
    } else {
        Err((s, SendingAnswerRefusal::StaleAnswer))
    }
}
```

- It takes the old state by value, so data such as `text` moves and is never
  cloned. It takes the input by reference.
- It returns one of the row's declared targets, or one of its declared refusals
  with the state handed back. A refusal must return the state as it came. The
  types only guarantee the same state kind, not unchanged data, so the story and
  property tests assert the value too.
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
- Do not name a state or input `State`, `Input`, `Refusal`, `Step` or `Machine`.
- The `GRAPH` constant keeps field and function text as the raw tokens you wrote.
  `Vec<u8>` appears as `Vec < u8 >`, and `a::b` as `a :: b`.

## The consumer pattern

The library computes the next state and nothing else. The consumer:

1. Reads the relevant fields of its stored record into the machine's thin state.
2. Calls `transition(state, input)`.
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
  The core crate is `#![no_std]` with no outside dependency (only its own macro
  crate).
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

## Non-goals

- No effects, logging, telemetry, clock or built-in machines and ids.
- No nesting or statecharts: independent parts are separate machines.
- No proto front end and no runtime interpreter.
