use crate::deliver::message;
use crate::machines::add;
use crate::private::{MayStart, Store};
use crate::round::Core;
use crate::which::{AtTheDoor, NeverMissing, Who};
use crate::{Door, Gone, HoldsMachine, Locked, Wired};
use alloc::boxed::Box;
use alloc::vec::Vec;
use state_graph::Machine;

type StateOf<T> = <<T as HoldsMachine>::Machine as Machine>::State;
pub(crate) type InputOf<T> = <<T as HoldsMachine>::Machine as Machine>::Input;
type SharedOf<T> = <<T as HoldsMachine>::Machine as Machine>::Shared;

/// One thing a handler asked for, run when the round reaches it.
pub(crate) type Item<A> = Box<dyn FnOnce(&mut A, &mut Core<'_, A>)>;

/// What a handler pushes into: starts and restores. `Me` is who is pushing: it decides what may
/// be started.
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
        let me = self.me.clone();
        self.items.push(Box::new(move |app, core| {
            let ids = S::ids(app, &me).into_iter();
            core.put_first(
                ids.map(|id| message::<A, S::T, Me>(id, input.clone(), None, me.clone())),
            );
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
    /// refused and the report says `wrong_start_state` or `duplicate`. `make` builds the struct
    /// around the `Locked` it is given; the program keeps a `Locked` of its own making.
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
        self.items.push(Box::new(move |app, core| {
            if <T::Machine as Machine>::state_name(&state) != <T::Machine as Machine>::GRAPH.start {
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
            add(app, core, id, value);
        }));
    }

    /// Changes the data beside a machine, never the machine.
    pub fn edit<T>(&mut self, id: T::Id, gone: Gone, change: impl FnOnce(&mut T) + 'static)
    where
        T: Wired<A>,
        A: Store<T>,
        Me: AtTheDoor,
    {
        self.items.push(Box::new(move |app, core| {
            if app.store_mut().edit(core.versions, &id, change) {
                core.report.lists_mut::<T>().edited.push(id);
            } else {
                core.report.missing::<T>(id, gone);
            }
        }));
    }

    /// Puts back a machine that was saved, in any state. It skips the start rules and runs no
    /// effect. A taken id is refused and reported as `duplicate`.
    pub fn restore<T>(&mut self, id: T::Id, value: T)
    where
        T: Wired<A>,
        A: Store<T>,
        Me: AtTheDoor,
    {
        self.items.push(Box::new(move |app, core| {
            if add(app, core, id.clone(), value) {
                core.report.lists_mut::<T>().restored.push(id);
            }
        }));
    }
}
