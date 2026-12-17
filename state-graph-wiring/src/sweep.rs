//! What keeps a machine alive: after the queue is empty, the sweep asks every machine whose
//! needs or own state were touched whether it still lives, marks those that do not, and removes
//! them in a fixed order. This file owns the marking and the order of removal; `round.rs` only
//! decides when it runs.
use crate::compute::{
    refresh, refresh_each, Compute, ComputeEach, HasComputed, HasComputedEach, ReadWord, ValueRead,
    Values,
};
use crate::limits::last_name;
use crate::machines::Touch;
use crate::picture::{describe, Described};
use crate::private::Store;
use crate::read::{Ctx, Read, Wake};
use crate::report::Report;
use crate::round::Core;
use crate::which::Ender;
use crate::{Door, Nothing, Outbox, Outside, Wired};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// What the sweep does with one machine type, as plain functions so that the app's list of
/// types needs no generics at run time.
struct Ops<A: Door> {
    /// The level: one more than the highest level among the types its needs read.
    level: usize,
    log_len: fn(&A) -> usize,
    check: fn(&mut A, &mut usize, &[usize]),
    remove: fn(&mut A, &mut Core<'_, A>),
    clear_log: fn(&mut A),
    audit: fn(&A) -> Result<(), String>,
    describe: fn() -> Described,
}

/// What the plan does with one value, as plain functions like `Ops`.
struct ValueOps<A: Door> {
    /// One more than the highest level among the values it reads.
    level: usize,
    /// Its full name.
    name: &'static str,
    /// Works it out again; says whether the output differs from the old one.
    refresh: fn(&A, &mut Values) -> bool,
    reads: fn(&mut Vec<ReadWord>),
}

/// What the plan does with the values of one `ComputeEach`.
struct EachOps<A: Door> {
    /// Its full name.
    name: &'static str,
    /// The full name of the machine type it is for.
    of: &'static str,
    /// Works the values out again and puts the ids that changed in the report, under the name
    /// it is given.
    refresh: fn(&A, &mut Values, &mut Report<A>, &'static str),
    reads: fn(&mut Vec<ReadWord>),
}

/// How far each machine type has looked in the log of each machine type during a round: the
/// place of reader `r` in the log of type `t` is `at[r * n + t]`, both by position in the app.
/// One flat list, so a round allocates once however many types the app has.
pub(crate) struct Seen {
    at: Vec<usize>,
    n: usize,
}

/// The machine types of the app, in field order. Written once for the app by the derive.
pub struct Plan<A: Door> {
    types: Vec<Ops<A>>,
    /// The values of the app, in field order.
    values: Vec<ValueOps<A>>,
    /// Positions in `values`, lowest level first: the order values are worked out in.
    value_order: Vec<usize>,
    /// The values of each machine, in field order. They are worked out after the others.
    each: Vec<EachOps<A>>,
}

impl<A: Door> Default for Plan<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Door> Plan<A> {
    pub fn new() -> Self {
        Self {
            types: Vec::new(),
            values: Vec::new(),
            value_order: Vec::new(),
            each: Vec::new(),
        }
    }

    /// Adds the next field's type, with its level from the table of needs.
    #[must_use]
    pub fn machine<T: Wired<A>>(mut self, level: usize) -> Self
    where
        A: Store<T>,
    {
        self.types.push(Ops {
            level,
            log_len: |app| <A as Store<T>>::store(app).log_len(),
            check: check::<A, T>,
            remove: remove::<A, T>,
            clear_log: |app| <A as Store<T>>::store_mut(app).clear_log(),
            audit: audit::<A, T>,
            describe: describe::<A, T>,
        });
        self
    }

    /// Adds the next `Computed` field's value, with its level from the table of reads.
    #[must_use]
    pub fn value<C: Compute<A>>(mut self, level: usize) -> Self
    where
        A: HasComputed<C>,
    {
        self.values.push(ValueOps {
            level,
            name: core::any::type_name::<C>(),
            refresh: refresh::<A, C>,
            reads: <C::Reads as ValueRead<A, Outside>>::words,
        });
        let mut order: Vec<usize> = (0..self.values.len()).collect();
        order.sort_by_key(|&at| self.values[at].level);
        self.value_order = order;
        self
    }

    /// Adds the next `ComputedEach` field's values.
    #[must_use]
    pub fn each_value<C: ComputeEach<A>>(mut self) -> Self
    where
        A: HasComputedEach<C> + Store<C::Of>,
    {
        self.each.push(EachOps {
            name: core::any::type_name::<C>(),
            of: core::any::type_name::<C::Of>(),
            refresh: |app, values, report, name| {
                let mut changed = Vec::new();
                refresh_each::<A, C>(app, values, report.added::<C::Of>(), &mut changed);
                report.keep_each_changed::<C>(name, changed);
            },
            reads: <C::Reads as ValueRead<A, C::Of>>::words,
        });
        self
    }

    /// The name a value is shown by: short, or the full path when another value of the app, of
    /// either kind, has the same short name. A generic value keeps what stands in its angle
    /// brackets.
    pub(crate) fn value_name(&self, full: &'static str) -> &'static str {
        let short = last_name(full);
        let same = self
            .values
            .iter()
            .map(|ops| ops.name)
            .chain(self.each.iter().map(|ops| ops.name))
            .filter(|name| last_name(name) == short)
            .count();
        if same > 1 {
            full
        } else {
            short
        }
    }

    /// The values the program holds, none worked out yet.
    pub(crate) fn empty_values(&self) -> Values {
        Values::with_len(self.values.len() + self.each.len())
    }

    /// Works every value out again, each after the values it reads, and the values of each
    /// machine after them all. What changed goes into `report`, when there is one.
    pub(crate) fn refresh_values(
        &self,
        app: &A,
        values: &mut Values,
        mut report: Option<&mut Report<A>>,
    ) {
        for &at in &self.value_order {
            let ops = &self.values[at];
            if (ops.refresh)(app, values) {
                if let Some(report) = report.as_mut() {
                    report.computed_changed.push(self.value_name(ops.name));
                }
            }
        }
        for ops in &self.each {
            let name = self.value_name(ops.name);
            match report.as_mut() {
                Some(report) => (ops.refresh)(app, values, report, name),
                None => (ops.refresh)(app, values, &mut Report::new(), name),
            }
        }
    }

    /// The positions of the values in `describe_values`, in the order they are worked out.
    pub(crate) fn value_order(&self) -> &[usize] {
        &self.value_order
    }

    /// What the values of each machine read: the value, the machine type, and the words.
    pub(crate) fn describe_each(&self) -> Vec<(&'static str, &'static str, Vec<ReadWord>)> {
        self.each
            .iter()
            .map(|ops| {
                let mut words = Vec::new();
                (ops.reads)(&mut words);
                (self.value_name(ops.name), ops.of, words)
            })
            .collect()
    }

    /// What the values read, by name, in field order.
    pub(crate) fn describe_values(&self) -> Vec<(&'static str, Vec<ReadWord>)> {
        self.values
            .iter()
            .map(|ops| {
                let mut words = Vec::new();
                (ops.reads)(&mut words);
                (self.value_name(ops.name), words)
            })
            .collect()
    }

    /// Positions in field order, lowest level first: the order machines are asked in, so that
    /// what a machine needs has been asked before it.
    fn asking_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by_key(|&at| self.types[at].level);
        order
    }

    /// What the types say about each machine type, in field order.
    pub(crate) fn describe_all(&self) -> Vec<Described> {
        self.types.iter().map(|ops| (ops.describe)()).collect()
    }

    /// Positions in field order, highest level first: the order machines are removed in, so
    /// that what needs another goes before it.
    pub(crate) fn removal_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by_key(|&at| core::cmp::Reverse(self.types[at].level));
        order
    }

    /// The places in the logs at the start of a round: nothing has been looked at.
    pub(crate) fn seen(&self) -> Seen {
        let n = self.types.len();
        Seen {
            at: alloc::vec![0; n * n],
            n,
        }
    }

    /// One sweep: marks every machine that does not live, and then removes the marked ones.
    /// What `on_end` pushes goes to the queue, or is thrown away
    /// if the round has stopped.
    ///
    /// One marking pass is enough. A type is asked after every type it needs, and a machine
    /// marked to end is already gone for everything that reads it (`Machines` does not show it),
    /// so no reader asked later sees a machine that is on its way out. The removals that follow
    /// change nothing a reader could still see, so a sweep needs no second pass of its own.
    /// A parent is always of another type, so a link goes from a type to one asked before it.
    pub(crate) fn sweep(&self, app: &mut A, core: &mut Core<'_, A>, seen: &mut Seen) {
        for at in self.asking_order() {
            (self.types[at].check)(
                app,
                &mut core.report.life_checks,
                &seen.at[at * seen.n..(at + 1) * seen.n],
            );
        }
        for at in self.removal_order() {
            (self.types[at].remove)(app, core);
        }
        // every reader has been asked about everything touched so far, the removals included
        for (t, ops) in self.types.iter().enumerate() {
            let len = (ops.log_len)(app);
            for place in seen.at.iter_mut().skip(t).step_by(seen.n) {
                *place = len;
            }
        }
    }

    /// The end of a call: nothing is remembered between calls.
    pub(crate) fn clear_logs(&self, app: &mut A) {
        for ops in &self.types {
            (ops.clear_log)(app);
        }
    }

    /// Checks the app from scratch, without the log or the marks of the sweep: every machine
    /// that lives has what it needs and says it lives. For tests.
    pub(crate) fn audit(&self, app: &A) -> Result<(), String> {
        for ops in &self.types {
            (ops.audit)(app)?;
        }
        Ok(())
    }
}

/// Asks the machines of type `T` that were woken in this pass, and marks those that do not
/// live.
fn check<A, T>(app: &mut A, life_checks: &mut usize, seen: &[usize])
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let ctx = Ctx { app: &*app, seen };
    let mut wake = Wake::<T::Id>::none();
    for (id, touch) in ctx.window::<T>() {
        if matches!(touch, Touch::Changed) {
            wake.ids.insert(id.clone());
        }
    }
    <T::Needs as Read<A, T>>::wake(&ctx, &mut wake);
    let store = <A as Store<T>>::store(ctx.app);
    let ids: Vec<T::Id> = if wake.all {
        store.iter().map(|(id, _)| id.clone()).collect()
    } else {
        wake.ids.into_iter().collect()
    };
    let mut ending = Vec::new();
    for id in ids {
        let Some(me) = store.get_any(&id) else {
            continue;
        };
        *life_checks += 1;
        let lives = match <T::Needs as Read<A, T>>::fetch(&ctx, &id, me) {
            None => false,
            Some(needs) => me.lives_while(needs),
        };
        if !lives {
            ending.push(id);
        }
    }
    let store = <A as Store<T>>::store_mut(app);
    for id in ending {
        store.mark(id);
    }
}

/// Removes the marked machines of type `T`, the higher id first, and runs each `on_end` after
/// its machine is out.
fn remove<A, T>(app: &mut A, core: &mut Core<'_, A>)
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let ids = <A as Store<T>>::store(app).marked_last_first();
    for id in ids {
        let Some(value) = <A as Store<T>>::store_mut(app).remove(&id) else {
            continue;
        };
        core.report.lists_mut::<T>().removed.push(id.clone());
        let mut outbox = Outbox::<A, Nothing>::new(Ender::of::<T>(id.clone()));
        value.on_end(&id, &mut outbox);
        core.take_ending(outbox);
    }
}

fn audit<A, T>(app: &A) -> Result<(), String>
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let store = <A as Store<T>>::store(app);
    let name = crate::limits::short_name::<T>();
    if store.has_marks() {
        return Err(format!("{name}: a machine is still marked to end"));
    }
    if !store.links_agree() {
        return Err(format!(
            "{name}: the links to parents and their index differ"
        ));
    }
    let ctx = Ctx { app, seen: &[] };
    for (id, me) in store.iter() {
        match <T::Needs as Read<A, T>>::fetch(&ctx, id, me) {
            None => return Err(format!("{name} {id:?} lives but a need is missing")),
            Some(needs) => {
                if !me.lives_while(needs) {
                    return Err(format!("{name} {id:?} lives but lives_while is false"));
                }
            }
        }
    }
    Ok(())
}
