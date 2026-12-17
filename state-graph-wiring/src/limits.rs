use crate::which::Who;
use crate::HoldsMachine;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use core::any::{Any, TypeId};

/// The three settings of a program. A round counts against them from its start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caps {
    /// How many times one sender may send one kind of input to one machine in one round.
    pub(crate) repeats: usize,
    /// How many machines of one type may be started in one round.
    pub(crate) spawns: usize,
    /// How many items handlers may add to the queue in one round, all kinds together.
    pub(crate) steps: usize,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            repeats: 1_000,
            spawns: 10_000,
            steps: 1_000_000,
        }
    }
}

/// How often each repeat key was seen: sender, target and input name. Nested by what the keys
/// already are, so a lookup copies no id.
type Counts<S, T> =
    BTreeMap<<S as Who>::MyId, BTreeMap<<T as HoldsMachine>::Id, BTreeMap<&'static str, usize>>>;

/// The counters of one round. They only count and answer; the other refusals stay in `add` and
/// `spawn`.
pub(crate) struct Limits {
    caps: Caps,
    repeats: BTreeMap<(TypeId, TypeId), Box<dyn Any>>,
    spawns: BTreeMap<TypeId, usize>,
    steps: usize,
}

impl Limits {
    pub(crate) fn new(caps: Caps) -> Self {
        Self {
            caps,
            repeats: BTreeMap::new(),
            spawns: BTreeMap::new(),
            steps: 0,
        }
    }

    /// Counts one message from machine `sender` of type `S` to machine `target` of type `T`.
    /// Counted by the input's name, not by what it carries: a number that grows by one would
    /// otherwise never repeat. `Err` is the sentence for the report.
    pub(crate) fn admit_repeat<S: Who, T: HoldsMachine>(
        &mut self,
        sender: &S::MyId,
        target: &T::Id,
        input: &'static str,
    ) -> Result<(), String> {
        let slot = self
            .repeats
            .entry((TypeId::of::<S>(), TypeId::of::<T>()))
            .or_insert_with(|| Box::new(Counts::<S, T>::new()));
        // The slot was made for exactly this pair of types, so the cast cannot miss.
        let Some(counts) = slot.downcast_mut::<Counts<S, T>>() else {
            return Ok(());
        };
        let Some(by_target) = slot_for(counts, sender) else {
            return Ok(());
        };
        let Some(by_input) = slot_for(by_target, target) else {
            return Ok(());
        };
        let seen = match by_input.get_mut(input) {
            Some(seen) => {
                *seen += 1;
                *seen
            }
            None => {
                by_input.insert(input, 1);
                1
            }
        };
        if seen > self.caps.repeats {
            return Err(format!(
                "cap_repeats: {} {:?} got {} {} times from {} {:?}",
                short_name::<T>(),
                target,
                input,
                self.caps.repeats,
                S::name(sender),
                sender
            ));
        }
        Ok(())
    }

    /// Counts `more` items that handlers are about to add. `false` means the round is over its
    /// step limit and nothing may be added. It counts before anything is built, so a long list
    /// costs nothing once the limit is passed.
    pub(crate) fn admit_steps(&mut self, more: usize) -> bool {
        self.steps = self.steps.saturating_add(more);
        self.steps <= self.caps.steps
    }

    /// The sentence for a step stop. `last` says what was being added.
    pub(crate) fn steps_sentence(&self, last: &str) -> String {
        format!(
            "cap_steps: one event caused {} steps; the last was {}",
            self.caps.steps, last
        )
    }

    /// Counts one machine of type `T` being started. `Err` is the sentence for the report.
    pub(crate) fn admit_spawn<T: HoldsMachine>(&mut self) -> Result<(), String> {
        let seen = self.spawns.entry(TypeId::of::<T>()).or_insert(0);
        *seen += 1;
        if *seen > self.caps.spawns {
            return Err(format!(
                "cap_spawns: {} was started {} times",
                short_name::<T>(),
                self.caps.spawns
            ));
        }
        Ok(())
    }
}

/// The entry for `key`, made when it is missing. A key is copied only the first time.
fn slot_for<'m, K: Ord + Clone, V: Default>(
    map: &'m mut BTreeMap<K, V>,
    key: &K,
) -> Option<&'m mut V> {
    if !map.contains_key(key) {
        map.insert(key.clone(), V::default());
    }
    map.get_mut(key)
}

/// The last name of a path. What stands in angle brackets is kept as it is: the name of
/// `app::Count<app::Call>` is `Count<app::Call>`.
pub(crate) fn last_name(full: &str) -> &str {
    let path = full.split('<').next().unwrap_or(full);
    match path.rfind("::") {
        Some(at) => &full[at + 2..],
        None => full,
    }
}

/// A type's own name, without its path.
pub(crate) fn short_name<T: ?Sized>() -> &'static str {
    last_name(core::any::type_name::<T>())
}
