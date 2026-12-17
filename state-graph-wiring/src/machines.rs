use crate::private::Store;
use crate::round::Core;
use crate::versions::{Stamp, Versions};
use crate::{Door, HoldsMachine, Locked, Wired};
use alloc::collections::BTreeMap;

/// Every wired struct of type `T`, by id. Having this field in the app struct is what makes
/// `T` exist in the app.
pub struct Machines<T: HoldsMachine> {
    entries: BTreeMap<T::Id, Entry<T>>,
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
        }
    }
}

impl<T: HoldsMachine + Clone> Clone for Machines<T> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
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

    pub(crate) fn machine_mut(&mut self, id: &T::Id) -> Option<&mut Locked<T::Machine>> {
        let entry = self.entries.get_mut(id)?;
        Some(entry.value.__derive_only_locked_mut())
    }

    pub(crate) fn machine_changed(&mut self, versions: &mut Versions, id: &T::Id) {
        if let Some(entry) = self.entries.get_mut(id) {
            entry.machine = versions.stamp();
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
        true
    }

    fn insert(&mut self, versions: &mut Versions, id: T::Id, value: T) {
        let now = versions.stamp();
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
