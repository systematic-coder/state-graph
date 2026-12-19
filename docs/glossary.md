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
  input by name and expands to one row per pair before any check runs. Without
  `by` it has one plain result; with `by` it has a group function.
- **Target**: a state a row may move to, such as `Answered` in
  `Sending + Answer => Answered | refused(stale_answer)`. A row declares its
  targets; its row function must return one of them.
- **Refusal**: an input that the machine turns down. It carries only a coded
  reason, such as `app.compose.stale_answer`; nothing else changes, and a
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
- **Given**: facts a machine needs from outside, declared in `given { name: Type }`.
  The caller builds one `Given` snapshot right before each step
  (`running.apply_with(&input, &given)`); row functions take `&Given` last and
  reactions read `change.given`. It always derives `Clone` and `PartialEq`.
- **Reaction**: the pure code that turns one `Change` into effects. It runs only
  when a row moves, never on a refusal or an `unchanged` answer. The generated
  `react_with` calls the reactions listed in the `reactions { f -> T; }` block of
  `machine!`, in that order.
- **Effect**: a value a reaction returns to say what should happen next (save,
  cancel request 7). The library returns effects in `Applied::Moved { effects }`
  and never carries them out.
- **Change**: what a reaction sees about one move: the input (`event`), the state
  before and after (`old`, `new`), the shared data before and after (`old_shared`,
  `new_shared`) and the given facts.
- **Unchanged**: an answer that is expected and changes nothing: `Step::Unchanged`,
  `Applied::Unchanged`. A row says it with `unchanged("why")` (always) or
  `| unchanged by f` (the row function decides at run time). It is not a move, so
  no reaction runs, and it is not a target in the graph.
- **Effects file**: a committed text file listing, for each row and target, each
  different combination of effects one step produced (`A, B | A, C`; `(no effects)`
  when some samples cause nothing). Written by `EffectsFile` in
  `state-graph-diagram`; a stale file is rewritten and the test fails.
- **Picture file**: a committed text file, made by `Program::<App>::picture().text()` from
  the types of an app: each machine's id type, `StartedBy`, `Needs` as written and
  `MAY_OUTLIVE` reason, and the order machines are removed in. Kept current by
  `assert_file_current` in `state-graph-diagram`: a stale file is rewritten and the test fails.
- **Value**: a fact about the whole app, worked out from machines and from other values: a
  struct with `impl Compute<App>`, a field `Computed<It>` in the app struct, and
  `program.value::<It>()`. It is worked out again from scratch once at the end of each call that
  added, moved, edited or removed a machine, and once when the program is built; nothing is
  remembered about what it read. `compute` must read nothing outside `Reads`.
- **Value of each machine** (`ComputeEach`, field `ComputedEach<C>`, `program.value_of::<C>(&id)`,
  `program.values_of::<C>()`): one output for each machine of one type, such as the row of a
  list. Worked out again in full for every machine, at the same time as the whole-app values
  and after them. Its `compute` gets the machine's id and what `Reads` names, which may include
  `SameId<Of>`.
- **each_changed**: `report.each_changed::<C>()`, the ids of machines whose value of `C` is new
  or differs from the one at the start of the call, and that are still there, in id order. A
  machine added in the call is always listed.
- **Reads**: what a value looks at: `Every<T>`, `MayBeMissing<Unique<T>>`, `Computed<Other>`,
  or two to four of them in a tuple.
- **MayBeMissing**: written around a reader in `Reads` that may find nothing (`Unique`, and
  `SameId` in a value of each machine); the item is an `Option`.
- **computed_changed**: the report's list of values whose output at the end of the call differs
  from the output at its start, in the order they are worked out.
- **no_effects**: a mark on a row that moves, `no_effects("why")`, promising that no
  reaction produces an effect for it. Reactions still run; the mark is checked
  by the effects test.
- **Same**: the target of a row that stays in the state it is in. It names the
  state, so it is a move and reactions run. `same | unchanged by f` lets a function
  choose between staying and changing nothing.
- **Group function**: the function a grouped row names with `by f` (also `same ... by f`
  on one state). It sees the input, the shared data and the given facts, never the
  state, and chooses between the group's targets, `same` and `unchanged`. Its types
  are named after it: `UseKeyResult` and `UseKeyRefusal`.
- **Shared data**: data declared once with `shared:` that lives beside the state.
  A row function changes a working copy that is kept only when the row moves.
  `except [..]` lists final states that have none. A row that can only enter such
  states gets the data as `&Books` (read only), since a write would be lost; a
  value to keep belongs in the final state's own data.
- **Running**: a machine in motion: its current state and shared data.
  `apply` and `apply_with` step it and return an `Applied`; the state and shared
  data change together on a move and not otherwise.
- **Applied**: what one input did to a `Running`: `Moved { effects }`,
  `Refused { reason }` or `Unchanged`.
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
- **Program**: the running app in `state-graph-wiring`. It owns the app struct, runs
  its rounds and gives read-only access to it (`app()`).
- **Machines**: the app struct's field type `Machines<T>`: every wired struct of
  type `T`, by id. Having the field is what makes `T` exist in the app.
- **Attached**: `Attached<App, T, V>`, kept by the host next to the `Program`: at most one outside
  value `V` (a key, a thread, a timer) for each live machine of type `T`, by id. `follow` after
  every call drops the value of a removed machine, so its `Drop` stops the work, and hands back
  the added ids whose work the host starts and keeps with `put`. A value is never kept for a
  machine that is not in the app.
- **HasMachines**: `HasMachines<T>`, which every app struct with a `Machines<T>` field has: the
  bound for code generic over the machine type, read with `program.machines::<T>()`.
- **Wired**: the trait one machine struct implements to say what starts it
  (`StartedBy`), what it needs (`Needs`) and whether it goes on (`lives_while`),
  what it does on its effects (`on_effect`) and on ending (`on_end`).
- **Needs**: the machines a machine reads to decide whether it lives: `Nothing`,
  `SameId<T>`, `Unique<T>`, `Every<T>`, `Parent<T>`, or two to four of them in a tuple. A
  machine whose need is missing ends without being asked.
- **SameId**: the machine of type `T` with the same id as this one.
- **Unique**: the one machine of type `T`; the app refuses a second.
- **Parent**: the machine of another type that this one hangs from. `Parent<T>` in `Needs`,
  and `impl HasParent<T>` (`parent_id`, `None` when it has no parent). The program reads the
  link once, when the machine is added, and an edit cannot move it. The child ends in the
  same sweep as its parent, before it.
- **MAY_OUTLIVE**: `Some("why")` on a machine that is started by another machine and goes on
  living after it. Without it, a machine started by another machine must have that machine in
  `Needs` (`SameId`, `Unique` or `Parent`).
- **Sweep**: the check after the queue is empty. It asks each machine whose need
  changed whether it lives, marks the ones that do not, and removes them: the types
  that need others first, a type's higher id before its lower.
- **Broken send**: a `send` to a need that was not there, because the machine was
  started without it, or started later in the same round. Listed in `report.broken::<T>()`.
- **Door**: the trait of the app that turns each event from outside into starts,
  restores, messages and edits, and names what the app hands back (`Out`).
- **Facts** (wiring): what the host knows that no machine holds, such as which window is on top. A plain
  struct, `Door::Facts`, given with every call and never kept. A machine reads it by writing `Facts`
  in `Needs`, and is asked whether it lives after every call. `program.settle(&facts)` is a call with
  no event.
- **Outside**: the marker for "started by an event from outside"; also the sender
  type of the door's outbox.
- **Round**: one event run until nothing is left to do: the door, then the queue
  until it is empty, then the sweep, then the queue again if the last words of the machines
  that ended sent anything, and so on until the queue is empty after a sweep. A limit that
  stops the round runs nothing more, throws away what waits, and still sweeps once. `send` runs one round, `send_all` one per event, and
  `restored` one whose door is the closure that puts the saved machines back.
- **Restore**: putting a saved machine back in any state, skipping the start rules
  and running no effect. Only the door's outbox can do it.
- **Message**: one input for one machine, made from an effect (or from the door) with
  `send`, `send_maybe` or `send_to`. It runs when the round reaches it in the queue.
- **Every**: the word for "every machine of this type", as in `send::<Every<Call>>(input)`.
  The machines are picked when the `send` is reached in the queue, so a machine whose
  start is already waiting gets the message too.
- **Gone**: what a message or an edit does when its machine is not there:
  `Ignore("why")`, listed in `ignored`, or `Report(&code)`, listed in `gone` with the
  code itself. There is no default: the sender always says.
- **Code**: a value (usually an enum of the app) that a host or a test acts on; the
  report holds the value, not text.
- **Refused** (wiring): `Refused<R>`, one refusal in a report: `Input(r)` holds the machine's own
  `Refusal` (`R`), `Start(why)` holds a `StartRefusal`. `report.refused::<T>()` lists them with the
  id. Its `code()` is the full code.
- **RefusedOf**: `RefusedOf<T>` is `Refused<R>` for the machine type `T`. Use it to name the type of
  `report.refused::<T>()` entries when the machine's own `Refusal` is in a private module.
- **StartRefusal**: why the program refused to start a machine: `WrongStartState`, `Duplicate`,
  `OnlyOne`, `ParentMissing` or `NotItsStarter`. Codes are fixed under `wiring.start`.
- **RefusedEntry**: one line of `report.all_refused()`: the machine's short name, its id as text and
  the full code. Every refusal of a call, of all types, in order.
- **Edit**: changing the data beside a machine, never the machine. Only an event at the
  door may do it (`out.edit::<T>(id, gone, change)`).
- **Emit**: handing an output of type `Door::Out` to the outside. The report returns
  the outputs in the order they were pushed.
- **Stop**: a round ended early because it hit a cap. The report's `stopped` holds one
  sentence, `dropped` the queue items thrown away, and `not_run` the unrun events of a
  `send_all`. Nothing is rolled back.
- **Cap**: a setting that ends a runaway round: `cap_repeats` (default 1,000),
  `cap_spawns` (default 10,000) and `cap_steps` (default 1,000,000, all items handlers add),
  all counted from the start of the round.
- **Repeat key**: what `cap_repeats` counts: sender machine and id, target machine and id,
  and the input's name (never its data). Door events are not counted.
- **Queue step**: one item of the queue run: a start, a restore, an edit, a message
  to one id, a `send` itself, and each message it turned into. `Report::steps` counts them.
