use crate::private::Store;
use crate::read::Read;
use crate::round::Core;
use crate::versions::{Stamp, Versions};
use crate::which::Ender;
use crate::{Door, HoldsMachine, Locked, Wired};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Every wired struct of type `T`, by id. Having this field in the app struct is what makes
/// `T` exist in the app.
pub struct Machines<T: HoldsMachine> {
    entries: BTreeMap<T::Id, Entry<T>>,
    /// For each parent, the machines of this type that have it as a parent.
    children: BTreeMap<Ender, BTreeSet<T::Id>>,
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

/// The touches of one round, in the order they happened. The log only grows while a round
/// runs; the end of the round clears it. Each reader keeps its own place in it. Machines marked
/// to end are kept here until they are removed.
struct Log<I> {
    touches: Vec<(I, Touch)>,
    marked: BTreeSet<I>,
}

impl<I> Default for Log<I> {
    fn default() -> Self {
        Self {
            touches: Vec::new(),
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
    /// The parents it was added with. Fixed for as long as the machine lives.
    parents: Vec<Ender>,
}

impl<T: HoldsMachine> Default for Machines<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            children: BTreeMap::new(),
            log: Log::default(),
        }
    }
}

impl<T: HoldsMachine + Clone> Clone for Machines<T> {
    /// The log is not copied: it is empty between calls, and a copy starts with none.
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            children: self.children.clone(),
            log: Log::default(),
        }
    }
}

impl<T: HoldsMachine> Machines<T> {
    /// The struct with this id, for reading. A machine the sweep has marked to end is not
    /// there: what reads `Machines` sees only what stays.
    pub fn get(&self, id: &T::Id) -> Option<&T> {
        if self.log.marked.contains(id) {
            return None;
        }
        self.get_any(id)
    }

    pub fn contains(&self, id: &T::Id) -> bool {
        self.get(id).is_some()
    }

    /// Every struct that is not ending, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (&T::Id, &T)> {
        self.entries
            .iter()
            .filter(|(id, _)| !self.log.marked.contains(*id))
            .map(|(id, entry)| (id, &entry.value))
    }

    pub fn len(&self) -> usize {
        self.entries.len() - self.log.marked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The struct with this id, also when it is marked to end. Only the sweep asks for this.
    pub(crate) fn get_any(&self, id: &T::Id) -> Option<&T> {
        self.entries.get(id).map(|entry| &entry.value)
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
        for parent in &entry.parents {
            if let Some(ids) = self.children.get_mut(parent) {
                ids.remove(id);
                if ids.is_empty() {
                    self.children.remove(parent);
                }
            }
        }
        self.log.touches.push((id.clone(), Touch::Removed));
        Some(entry.value)
    }

    /// The id of this machine's parent of type `P`, as it was when the machine was added.
    pub(crate) fn parent_link<P: HoldsMachine>(&self, id: &T::Id) -> Option<&P::Id> {
        self.entries
            .get(id)?
            .parents
            .iter()
            .find_map(|parent| parent.id_of::<P>())
    }

    /// The machines of this type that have this parent.
    pub(crate) fn children_of(&self, parent: &Ender) -> Option<&BTreeSet<T::Id>> {
        self.children.get(parent)
    }

    /// The links and the index of them name the same machines. For the audit.
    pub(crate) fn links_agree(&self) -> bool {
        let linked: usize = self.entries.values().map(|entry| entry.parents.len()).sum();
        let indexed: usize = self.children.values().map(BTreeSet::len).sum();
        linked == indexed
            && self.children.values().all(|ids| !ids.is_empty())
            && self.entries.iter().all(|(id, entry)| {
                entry.parents.iter().all(|parent| {
                    self.children
                        .get(parent)
                        .is_some_and(|ids| ids.contains(id))
                })
            })
    }

    /// The touches from a reader's place in the log to its end.
    pub(crate) fn window_from(&self, from: usize) -> &[(T::Id, Touch)] {
        self.log.touches.get(from..).unwrap_or(&[])
    }

    /// How far the log has grown: a reader that has looked at all of it is at this place.
    pub(crate) fn log_len(&self) -> usize {
        self.log.touches.len()
    }

    /// The end of a round: the log starts again.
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

    fn insert(&mut self, versions: &mut Versions, id: T::Id, value: T, parents: Vec<Ender>) {
        let now = versions.stamp();
        self.log.touches.push((id.clone(), Touch::Added));
        for parent in &parents {
            self.children
                .entry(parent.clone())
                .or_default()
                .insert(id.clone());
        }
        self.entries.insert(
            id,
            Entry {
                value,
                spawned: now,
                machine: now,
                data: now,
                parents,
            },
        );
    }
}

/// How a machine comes in.
pub(crate) enum Start<'a> {
    /// A start, by the machine that sends it, or by none when an event from outside does.
    By(Option<&'a Ender>),
    /// A restore: nothing is asked of who sent it or whether its parent is there.
    Restore,
}

/// The one way a machine gets into the store, for `spawn` and for `restore`. A taken id is
/// refused and reported, and the machine already there is left alone. A start whose named
/// parent is not there is refused as `parent_missing`; a restore does not look, because the
/// parent may come later in the same restore, and the sweep ends a machine whose parent never
/// came. Returns whether the machine went in.
pub(crate) fn add<A, T>(
    app: &mut A,
    core: &mut Core<'_, A>,
    id: T::Id,
    value: T,
    start: Start<'_>,
) -> bool
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let machines = app.store_mut();
    if machines.get_any(&id).is_some() {
        core.report.lists_mut::<T>().refused.push((id, "duplicate"));
        return false;
    }
    if <A as Store<T>>::ONLY_ONE && !machines.is_empty() {
        core.report.lists_mut::<T>().refused.push((id, "only_one"));
        return false;
    }
    let mut parents = Vec::new();
    <T::Needs as Read<A, T>>::links(&value, &mut parents);
    if let Start::By(starter) = start {
        if T::MAY_OUTLIVE.is_none()
            && starter.is_some_and(|starter| {
                <T::Needs as Read<A, T>>::is_its_starter(&id, &parents, starter) == Some(false)
            })
        {
            core.report
                .lists_mut::<T>()
                .refused
                .push((id, "not_its_starter"));
            return false;
        }
        if <T::Needs as Read<A, T>>::missing_parent(app, &parents) {
            core.report
                .lists_mut::<T>()
                .refused
                .push((id, "parent_missing"));
            return false;
        }
    }
    app.store_mut()
        .insert(core.versions, id.clone(), value, parents);
    core.report.lists_mut::<T>().added.push(id);
    true
}
