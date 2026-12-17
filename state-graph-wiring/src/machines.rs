use crate::private::Store;
use crate::round::Core;
use crate::versions::{Stamp, Versions};
use crate::{Door, HoldsMachine, Locked, Wired};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Every wired struct of type `T`, by id. Having this field in the app struct is what makes
/// `T` exist in the app.
pub struct Machines<T: HoldsMachine> {
    entries: BTreeMap<T::Id, Entry<T>>,
    log: Log<T::Id>,
}

/// What happened to a machine, for the sweep that decides who still lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Touch {
    /// The machine moved.
    Machine,
    /// The data beside the machine was edited.
    Data,
    Added,
    Removed,
    /// The sweep decided the machine ends. Machines that read it see it as missing from now on.
    Marked,
}

/// The touches of one call, in the order they happened, and the sweep's place in them. The
/// log only grows while a call runs; the end of the call clears it. Machines marked to end are
/// kept here until they are removed.
struct Log<I> {
    touches: Vec<(I, Touch)>,
    /// The sweep's pass looks at `touches[from..to]`.
    from: usize,
    to: usize,
    marked: BTreeSet<I>,
}

impl<I> Default for Log<I> {
    fn default() -> Self {
        Self {
            touches: Vec::new(),
            from: 0,
            to: 0,
            marked: BTreeSet::new(),
        }
    }
}

#[derive(Clone)]
struct Entry<T> {
    value: T,
    spawned: Stamp,
    machine: Stamp,
    data: Stamp,
}

impl<T: HoldsMachine> Default for Machines<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            log: Log::default(),
        }
    }
}

impl<T: HoldsMachine + Clone> Clone for Machines<T> {
    /// The log is not copied: it is empty between calls, and a copy starts with none.
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            log: Log::default(),
        }
    }
}

impl<T: HoldsMachine> Machines<T> {
    /// The struct with this id, for reading.
    pub fn get(&self, id: &T::Id) -> Option<&T> {
        self.entries.get(id).map(|entry| &entry.value)
    }

    pub fn contains(&self, id: &T::Id) -> bool {
        self.entries.contains_key(id)
    }

    /// Every struct, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (&T::Id, &T)> {
        self.entries.iter().map(|(id, entry)| (id, &entry.value))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// When this id was last started. Not part of the API.
    #[doc(hidden)]
    pub fn spawn_stamp(&self, id: &T::Id) -> Option<Stamp> {
        self.entries.get(id).map(|entry| entry.spawned)
    }

    /// When this id's machine last changed. Not part of the API.
    #[doc(hidden)]
    pub fn machine_stamp(&self, id: &T::Id) -> Option<Stamp> {
        self.entries.get(id).map(|entry| entry.machine)
    }

    /// When the data beside this id's machine last changed. Not part of the API.
    #[doc(hidden)]
    pub fn data_stamp(&self, id: &T::Id) -> Option<Stamp> {
        self.entries.get(id).map(|entry| entry.data)
    }

    /// The struct with this id, unless the sweep has marked it to end. What a machine reads
    /// through `SameId` and `Unique`: a machine that is ending is already missing to those that
    /// need it.
    pub(crate) fn live(&self, id: &T::Id) -> Option<&T> {
        if self.log.marked.contains(id) {
            return None;
        }
        self.get(id)
    }

    /// The first struct that is not marked to end.
    pub(crate) fn first_live(&self) -> Option<&T> {
        self.entries
            .iter()
            .find(|(id, _)| !self.log.marked.contains(*id))
            .map(|(_, entry)| &entry.value)
    }

    pub(crate) fn is_marked(&self, id: &T::Id) -> bool {
        self.log.marked.contains(id)
    }

    pub(crate) fn has_marks(&self) -> bool {
        !self.log.marked.is_empty()
    }

    /// Marks a machine to end and tells the readers of it.
    pub(crate) fn mark(&mut self, id: T::Id) {
        if self.log.marked.insert(id.clone()) {
            self.log.touches.push((id, Touch::Marked));
        }
    }

    /// The ids marked to end, the higher id first.
    pub(crate) fn marked_last_first(&self) -> Vec<T::Id> {
        self.log.marked.iter().rev().cloned().collect()
    }

    /// Takes a machine out. It is no longer marked, and the removal is in the log.
    pub(crate) fn remove(&mut self, id: &T::Id) -> Option<T> {
        self.log.marked.remove(id);
        let entry = self.entries.remove(id)?;
        self.log.touches.push((id.clone(), Touch::Removed));
        Some(entry.value)
    }

    /// The touches the current sweep pass looks at.
    pub(crate) fn window(&self) -> &[(T::Id, Touch)] {
        &self.log.touches[self.log.from..self.log.to]
    }

    /// A pass looks at every touch up to now.
    pub(crate) fn begin_pass(&mut self) {
        self.log.to = self.log.touches.len();
    }

    /// What a pass looked at is not looked at again.
    pub(crate) fn end_pass(&mut self) {
        self.log.from = self.log.to;
    }

    /// The end of a call: the log and the sweep's place in it start again.
    pub(crate) fn clear_log(&mut self) {
        self.log = Log::default();
    }

    /// Both stamps of an entry are never before its start. For the audit.
    pub(crate) fn stamps_in_order(&self) -> Option<&T::Id> {
        self.entries
            .iter()
            .find(|(_, entry)| entry.machine < entry.spawned || entry.data < entry.spawned)
            .map(|(id, _)| id)
    }

    pub(crate) fn machine_mut(&mut self, id: &T::Id) -> Option<&mut Locked<T::Machine>> {
        let entry = self.entries.get_mut(id)?;
        Some(entry.value.__derive_only_locked_mut())
    }

    pub(crate) fn machine_changed(&mut self, versions: &mut Versions, id: &T::Id) {
        if let Some(entry) = self.entries.get_mut(id) {
            entry.machine = versions.stamp();
            self.log.touches.push((id.clone(), Touch::Machine));
        }
    }

    /// Runs the closure on the struct and puts the program's own machine back.
    pub(crate) fn edit(
        &mut self,
        versions: &mut Versions,
        id: &T::Id,
        change: impl FnOnce(&mut T),
    ) -> bool {
        let Some(entry) = self.entries.get_mut(id) else {
            return false;
        };
        let mine = entry.value.machine().clone();
        change(&mut entry.value);
        *entry.value.__derive_only_locked_mut() = mine;
        entry.data = versions.stamp();
        self.log.touches.push((id.clone(), Touch::Data));
        true
    }

    fn insert(&mut self, versions: &mut Versions, id: T::Id, value: T) {
        let now = versions.stamp();
        self.log.touches.push((id.clone(), Touch::Added));
        self.entries.insert(
            id,
            Entry {
                value,
                spawned: now,
                machine: now,
                data: now,
            },
        );
    }
}

/// The one way a machine gets into the store, for `spawn` and for `restore`. A taken id is
/// refused and reported, and the machine already there is left alone. Returns whether the
/// machine went in.
pub(crate) fn add<A, T>(app: &mut A, core: &mut Core<'_, A>, id: T::Id, value: T) -> bool
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let machines = app.store_mut();
    if machines.contains(&id) {
        core.report.lists_mut::<T>().refused.push((id, "duplicate"));
        return false;
    }
    if <A as Store<T>>::ONLY_ONE && !machines.is_empty() {
        core.report.lists_mut::<T>().refused.push((id, "only_one"));
        return false;
    }
    machines.insert(core.versions, id.clone(), value);
    core.report.lists_mut::<T>().added.push(id);
    true
}
