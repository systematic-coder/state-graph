use crate::__private::Store;
use crate::{Door, HoldsMachine, Program, Report, Wired};
use alloc::collections::BTreeMap;
use core::marker::PhantomData;

/// Data and work outside the program, one value for each live machine of type `T`: a key pair,
/// typed text, a listener, a thread, a timer. The host keeps it next to the `Program`, never
/// inside a machine, because a report prints machines.
///
/// An entry exists only for a machine that is in the app. Dropping the value is how the work
/// stops, so put the cancel or the wipe in its `Drop`. Call [`follow`](Self::follow) after every
/// call that gave a report.
///
/// There is no `Debug` and no `Clone`: the value may be a secret.
pub struct Attached<A, T: HoldsMachine, V> {
    values: BTreeMap<T::Id, V>,
    app: PhantomData<fn() -> A>,
}

impl<A, T: HoldsMachine, V> Default for Attached<A, T, V> {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            app: PhantomData,
        }
    }
}

impl<A, T, V> Attached<A, T, V>
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes the entries match the app after a call, in three steps:
    ///
    /// 1. drops the value of every id in `report.removed::<T>()`, also an id that is in the app
    ///    again because the same call used it again;
    /// 2. drops every value whose id is not in the app, so a report that was not followed does
    ///    no harm;
    /// 3. calls `start` for each id in `report.added::<T>()` that is in the app and has no
    ///    value. `None` means that this machine needs no outside work.
    pub fn follow(
        &mut self,
        program: &Program<A>,
        report: &Report<A>,
        mut start: impl FnMut(&T::Id, &T) -> Option<V>,
    ) {
        let machines = program.app().store();
        for id in report.removed::<T>() {
            self.values.remove(id);
        }
        if !self.values.is_empty() {
            self.values.retain(|id, _| machines.contains(id));
        }
        for id in report.added::<T>() {
            if self.values.contains_key(id) {
                continue;
            }
            if let Some(machine) = machines.get(id) {
                if let Some(value) = start(id, machine) {
                    self.values.insert(id.clone(), value);
                }
            }
        }
    }

    /// Keeps data that arrives later, such as a finished key, for a machine that is in the app.
    /// The value that was there is dropped. When the machine is not in the app the value is
    /// handed back, and nothing is kept.
    pub fn put(&mut self, program: &Program<A>, id: T::Id, value: V) -> Result<(), V> {
        if !program.app().store().contains(&id) {
            return Err(value);
        }
        self.values.insert(id, value);
        Ok(())
    }
}

impl<A, T: HoldsMachine, V> Attached<A, T, V> {
    pub fn get(&self, id: &T::Id) -> Option<&V> {
        self.values.get(id)
    }

    pub fn get_mut(&mut self, id: &T::Id) -> Option<&mut V> {
        self.values.get_mut(id)
    }

    /// Moves the value out, for example to `put` it for another machine. Nothing is dropped.
    pub fn take(&mut self, id: &T::Id) -> Option<V> {
        self.values.remove(id)
    }

    /// Every value, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (&T::Id, &V)> {
        self.values.iter()
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}
