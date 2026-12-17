use crate::machines::add;
use crate::private::{MayStart, Store};
use crate::round::Core;
use crate::{Door, HoldsMachine, Locked, Outside, Wired};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::marker::PhantomData;
use state_graph::Machine;

type StateOf<T> = <<T as HoldsMachine>::Machine as Machine>::State;
type SharedOf<T> = <<T as HoldsMachine>::Machine as Machine>::Shared;

/// One thing a handler asked for, run when the round reaches it.
pub(crate) type Item<A> = Box<dyn FnOnce(&mut A, &mut Core<'_, A>)>;

/// What a handler pushes into: starts and restores. `Me` is who is pushing: it decides what may
/// be started.
pub struct Outbox<A: Door, Me> {
    items: Vec<Item<A>>,
    me: PhantomData<fn() -> Me>,
}

impl<A: Door, Me> Outbox<A, Me> {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            me: PhantomData,
        }
    }

    pub(crate) fn into_items(self) -> Vec<Item<A>> {
        self.items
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
            let mine = Locked::at(state, shared);
            let mut value = make(mine.clone());
            *value.__derive_only_locked_mut() = mine;
            add(app, core, id, value);
        }));
    }
}

impl<A: Door> Outbox<A, Outside> {
    /// Puts back a machine that was saved, in any state. It skips the start rules and runs no
    /// effect. A taken id is refused and reported as `duplicate`.
    pub fn restore<T>(&mut self, id: T::Id, value: T)
    where
        T: Wired<A>,
        A: Store<T>,
    {
        self.items.push(Box::new(move |app, core| {
            if add(app, core, id.clone(), value) {
                core.report.lists_mut::<T>().restored.push(id);
            }
        }));
    }
}
