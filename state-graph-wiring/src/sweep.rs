//! What keeps a machine alive: after the queue is empty, the sweep asks every machine whose
//! needs or own state were touched whether it still lives, marks those that do not, and removes
//! them in a fixed order. This file owns the marking and the order of removal; `round.rs` only
//! decides when it runs.
use crate::machines::Touch;
use crate::private::Store;
use crate::read::{Ctx, Read, Wake};
use crate::round::Core;
use crate::which::Ender;
use crate::{Door, Nothing, Outbox, Wired};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// What the sweep does with one machine type, as plain functions so that the app's list of
/// types needs no generics at run time.
struct Ops<A: Door> {
    /// The level: one more than the highest level among the types its needs read.
    level: u8,
    begin_pass: fn(&mut A),
    end_pass: fn(&mut A),
    check: fn(&mut A, &mut usize) -> usize,
    remove: fn(&mut A, &mut Core<'_, A>) -> usize,
    clear_log: fn(&mut A),
    audit: fn(&A) -> Result<(), String>,
}

/// The machine types of the app, in field order. Written once for the app by the derive.
pub struct Plan<A: Door> {
    types: Vec<Ops<A>>,
}

impl<A: Door> Default for Plan<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Door> Plan<A> {
    pub fn new() -> Self {
        Self { types: Vec::new() }
    }

    /// Adds the next field's type, with its level from the table of needs.
    #[must_use]
    pub fn machine<T: Wired<A>>(mut self, level: u8) -> Self
    where
        A: Store<T>,
    {
        self.types.push(Ops {
            level,
            begin_pass: |app| <A as Store<T>>::store_mut(app).begin_pass(),
            end_pass: |app| <A as Store<T>>::store_mut(app).end_pass(),
            check: check::<A, T>,
            remove: remove::<A, T>,
            clear_log: |app| <A as Store<T>>::store_mut(app).clear_log(),
            audit: audit::<A, T>,
        });
        self
    }

    /// Positions in field order, lowest level first: the order machines are asked in, so that
    /// what a machine needs has been asked before it.
    fn asking_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by_key(|&at| self.types[at].level);
        order
    }

    /// Positions in field order, highest level first: the order machines are removed in, so
    /// that what needs another goes before it.
    fn removal_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by_key(|&at| core::cmp::Reverse(self.types[at].level));
        order
    }

    /// One sweep: marks every machine that does not live, until a pass marks nothing new, and
    /// then removes the marked ones. Returns how many were removed. What `on_end` pushes goes
    /// to the queue, or is thrown away if the round has stopped.
    pub(crate) fn sweep(&self, app: &mut A, core: &mut Core<'_, A>) -> usize {
        let asking = self.asking_order();
        loop {
            for ops in &self.types {
                (ops.begin_pass)(app);
            }
            let mut marked = 0;
            for &at in &asking {
                marked += (self.types[at].check)(app, &mut core.report.life_checks);
            }
            for ops in &self.types {
                (ops.end_pass)(app);
            }
            if marked == 0 {
                break;
            }
        }
        let mut removed = 0;
        for at in self.removal_order() {
            removed += (self.types[at].remove)(app, core);
        }
        removed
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
/// live. Returns how many it marked.
fn check<A, T>(app: &mut A, life_checks: &mut usize) -> usize
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let ctx = Ctx { app: &*app };
    let mut wake = Wake::<T::Id>::none();
    for (id, touch) in <A as Store<T>>::store(ctx.app).window() {
        // a machine that was marked or removed does not need asking again
        if matches!(touch, Touch::Machine | Touch::Data | Touch::Added) {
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
        if store.is_marked(&id) {
            continue;
        }
        let Some(me) = store.get(&id) else { continue };
        *life_checks += 1;
        let lives = match <T::Needs as Read<A, T>>::fetch(&ctx, &id, me) {
            None => false,
            Some(needs) => me.lives_while(needs),
        };
        if !lives {
            ending.push(id);
        }
    }
    let count = ending.len();
    let store = <A as Store<T>>::store_mut(app);
    for id in ending {
        store.mark(id);
    }
    count
}

/// Removes the marked machines of type `T`, the higher id first, and runs each `on_end` after
/// its machine is out. Returns how many went.
fn remove<A, T>(app: &mut A, core: &mut Core<'_, A>) -> usize
where
    A: Door + Store<T>,
    T: Wired<A>,
{
    let ids = <A as Store<T>>::store(app).marked_last_first();
    let mut removed = 0;
    for id in ids {
        let Some(value) = <A as Store<T>>::store_mut(app).remove(&id) else {
            continue;
        };
        removed += 1;
        core.report.lists_mut::<T>().removed.push(id.clone());
        let mut outbox = Outbox::<A, Nothing>::new(Ender::of::<T>(id.clone()));
        value.on_end(&id, &mut outbox);
        core.take_ending(outbox);
    }
    removed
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
    if let Some(id) = store.stamps_in_order() {
        return Err(format!(
            "{name} {id:?}: a stamp is before the machine's start"
        ));
    }
    let ctx = Ctx { app };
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
