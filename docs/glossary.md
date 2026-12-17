# Glossary

Words used in the code, the README and the diagrams.

- **State**: one situation the machine can be in, such as `Sending`. A state may
  carry data (`Sending { text, request }`). The generated `State` enum holds one
  of them.
- **Input**: anything that comes from outside the machine, such as a tap, a
  server reply or a timer. The machine does not care where it came from. The
  generated `Input` enum holds one of them.
- **Transition**: the act of applying an input to a state. `transition(&state,
  &input)` performs one and returns a `Step`; the caller keeps the old state.
- **Row**: the entry in the table for one (state, input) pair. Each pair has
  exactly one row, and every pair must have one.
- **Grouped row**: one written line that stands for several rows, such as
  `[Idle, Done] + Pause => refused(not_uploading);`. It lists every state or
  input by name and expands to one row per pair before any check runs. It has
  no row function and one plain result.
- **Target**: a state a row may move to, such as `Answered` in
  `Sending + Answer => Answered | refused(stale_answer)`. A row declares its
  targets; its row function must return one of them.
- **Refusal**: an input that the machine turns down. It carries only a coded
  reason, such as `structmux.compose.stale_answer`; nothing else changes, and a
  row function returns the reason alone. A refusal is an expected outcome, not a
  crash, so its class is `Logical`.
- **Row function**: the function a consumer writes for a row that carries data
  into a target or decides between targets and refusals. It takes the old state
  and the input by reference (and the shared data by `&mut`, if the machine
  declares any).
- **Step**: the result of one transition: `Moved` (the new state), `Refused` (the
  refusal's reason) or `Unchanged` (expected, nothing to do).
- **Start state**: the state a machine begins in, set by `start:`.
- **Final state**: a state with no way out, listed in `final:`. A machine that
  reaches one has finished.
- **Graph**: the machine's table as constant data (`GRAPH`). Checks, diagrams and
  tests read it.
- **Actions**: the consumer's pure function `actions(old, new)` that turns a
  change of state into commands. It is not part of the library.
- **Tag**: a label of your choosing that travels with one input through a fold
  (a request id, a line number) and comes back with its result.
- **Run**: what a fold returns on success: the start state and every step that
  moved, each with its position, tag and new state.
- **Skipped**: an input that `fold_skip` refused and went past. The state
  carries on as it was.
- **Fold**: feeding a batch of inputs through a step one after another
  (`fold_stop`, `fold_skip`).
- **Settle**: visiting keys, smallest first, where visiting a key may queue
  more, until none are waiting or the visit cap is hit.
- **Key order**: the `Ord` of the key type is the visit order in `settle`. A key
  must sort after everything it reads.
- **Glitch**: a key visited while something it reads is stale (changed, but not
  yet visited).
- **Over cap**: `settle` used all its allowed visits with keys still waiting.
