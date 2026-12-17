use crate::deliver::message;
use crate::limits::short_name;
use crate::machines::{add, Start};
use crate::private::{MayStart, Store};
use crate::round::Core;
use crate::which::{AtTheDoor, CanBeGone, NeverMissing, Which, Who};
use crate::{Door, Gone, HoldsMachine, Locked, Wired};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::marker::PhantomData;
use state_graph::Machine;

type StateOf<T> = <<T as HoldsMachine>::Machine as Machine>::State;
pub(crate) type InputOf<T> = <<T as HoldsMachine>::Machine as Machine>::Input;
type SharedOf<T> = <<T as HoldsMachine>::Machine as Machine>::Shared;

/// One thing a handler asked for, run when the round reaches it.
pub(crate) type Item<A> = Box<dyn Step<A>>;

/// An item of the queue: it runs once, and can say in words what it is, for the sentence of a
/// stop.
pub(crate) trait Step<A: Door> {
    fn run(self: Box<Self>, app: &mut A, core: &mut Core<'_, A>);
    fn describe(&self) -> String;
}

/// A start, an edit or a restore: what it is is told by the type alone.
struct Plain<F> {
    run: F,
    what: fn() -> String,
}

impl<A: Door, F: FnOnce(&mut A, &mut Core<'_, A>)> Step<A> for Plain<F> {
    fn run(self: Box<Self>, app: &mut A, core: &mut Core<'_, A>) {
        (self.run)(app, core);
    }

    fn describe(&self) -> String {
        (self.what)()
    }
}

fn plain<A: Door>(
    what: fn() -> String,
    run: impl FnOnce(&mut A, &mut Core<'_, A>) + 'static,
) -> Item<A> {
    Box::new(Plain { run, what })
}

fn text<T: HoldsMachine>(verb: &str) -> String {
    format!("{verb} {}", short_name::<T>())
}

/// A `send` or `send_maybe` that has not been turned into messages. `gone` is `None` for a
/// `send`: its machines cannot be missing.
struct SendToWord<A, S: Which<A, Me>, Me: Who>
where
    A: Door + Store<S::T>,
{
    input: InputOf<S::T>,
    me: Me::MyId,
    gone: Option<Gone>,
    word: PhantomData<fn() -> S>,
}

impl<A, S, Me> Step<A> for SendToWord<A, S, Me>
where
    A: Door + Store<S::T>,
    S: Which<A, Me>,
    Me: Who,
{
    fn run(self: Box<Self>, app: &mut A, core: &mut Core<'_, A>) {
        let Self {
            input, me, gone, ..
        } = *self;
        let ids = S::ids(app, &me);
        if ids.is_empty() {
            if S::ONE {
                core.report.missing::<S::T>(None, gone);
            }
            return;
        }
        core.put_first::<Me>(
            ids.into_iter()
                .map(|id| message::<A, S::T, Me>(id, input.clone(), gone, me.clone())),
        );
    }

    fn describe(&self) -> String {
        format!(
            "{} {:?} sending {} to {}, before it was turned into messages",
            Me::name(&self.me),
            self.me,
            <<S::T as HoldsMachine>::Machine as Machine>::input_name(&self.input),
            short_name::<S::T>()
        )
    }
}

/// What a handler pushes into: starts, messages, edits, restores and outputs. `Me` is who is
/// pushing: it decides what may be started and sent, and only the door may edit and restore.
pub struct Outbox<A: Door, Me: Who> {
    items: Vec<Item<A>>,
    out: Vec<A::Out>,
    me: Me::MyId,
}

impl<A: Door, Me: Who> Outbox<A, Me> {
    pub(crate) fn new(me: Me::MyId) -> Self {
        Self {
            items: Vec::new(),
            out: Vec::new(),
            me,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Item<A>>, Vec<A::Out>) {
        (self.items, self.out)
    }

    /// One input to machines that cannot be missing: `out.send::<Every<Call>>(input)`.
    pub fn send<S>(&mut self, input: InputOf<S::T>)
    where
        S: NeverMissing<A, Me>,
        A: Store<S::T>,
    {
        self.items.push(Box::new(SendToWord::<A, S, Me> {
            input,
            me: self.me.clone(),
            gone: None,
            word: PhantomData,
        }));
    }

    /// One input to a machine that may be missing: `out.send_maybe::<SameId<Call>>(input, gone)`.
    /// `gone` says what happens when it is not there.
    pub fn send_maybe<S>(&mut self, input: InputOf<S::T>, gone: Gone)
    where
        S: CanBeGone<A, Me>,
        A: Store<S::T>,
    {
        self.items.push(Box::new(SendToWord::<A, S, Me> {
            input,
            me: self.me.clone(),
            gone: Some(gone),
            word: PhantomData,
        }));
    }

    /// One input to the machine with this id.
    pub fn send_to<T>(&mut self, id: T::Id, input: InputOf<T>, gone: Gone)
    where
        T: Wired<A>,
        A: Store<T>,
    {
        self.items
            .push(message::<A, T, Me>(id, input, Some(gone), self.me.clone()));
    }

    /// Hands an output to the outside world.
    pub fn emit(&mut self, out: A::Out) {
        self.out.push(out);
    }

    /// Starts a machine of type `T`. Allowed only where `Me` is what `T` is `StartedBy`. The
    /// state must be the machine's start state, and the id must be free: otherwise the start is
    /// refused and the report says `wrong_start_state`, `duplicate`, `only_one`, `parent_missing` or
    /// `not_its_starter` (the machine it needs of the starter's type, as `SameId` or `Parent`, is
    /// not the one that sends this start; it does not apply with `MAY_OUTLIVE`). `make` builds
    /// the struct around the `Locked` it is given; the program keeps a `Locked` of its own
    /// making.
    pub fn spawn<T>(
        &mut self,
        id: T::Id,
        state: StateOf<T>,
        shared: SharedOf<T>,
        make: impl FnOnce(Locked<T::Machine>) -> T + 'static,
    ) where
        T: Wired<A>,
        A: Store<T>,
        T::StartedBy: MayStart<Me>,
    {
        let starter = Me::machine(&self.me);
        self.items.push(plain(
            || text::<T>("a start of"),
            move |app, core| {
                if <T::Machine as Machine>::state_name(&state)
                    != <T::Machine as Machine>::GRAPH.start
                {
                    core.report
                        .lists_mut::<T>()
                        .refused
                        .push((id, "wrong_start_state"));
                    return;
                }
                if let Err(why) = core.limits.admit_spawn::<T>() {
                    core.stop(why);
                    return;
                }
                let mine = Locked::at(state, shared);
                let mut value = make(mine.clone());
                *value.__derive_only_locked_mut() = mine;
                add(app, core, id, value, Start::By(starter.as_ref()));
            },
        ));
    }

    /// Changes the data beside a machine, never the machine.
    pub fn edit<T>(&mut self, id: T::Id, gone: Gone, change: impl FnOnce(&mut T) + 'static)
    where
        T: Wired<A>,
        A: Store<T>,
        Me: AtTheDoor,
    {
        self.items.push(plain(
            || text::<T>("an edit of"),
            move |app: &mut A, core| {
                if app.store_mut().edit(&id, change) {
                    core.report.lists_mut::<T>().edited.push(id);
                } else {
                    core.report.missing::<T>(Some(id), Some(gone));
                }
            },
        ));
    }

    /// Puts back a machine that was saved, in any state. It skips the start rules and runs no
    /// effect. A taken id is refused and reported as `duplicate`.
    pub fn restore<T>(&mut self, id: T::Id, value: T)
    where
        T: Wired<A>,
        A: Store<T>,
        Me: AtTheDoor,
    {
        self.items.push(plain(
            || text::<T>("a restore of"),
            move |app, core| {
                if add(app, core, id.clone(), value, Start::Restore) {
                    core.report.lists_mut::<T>().restored.push(id);
                }
            },
        ));
    }
}
