use crate::compute::HasComputedEach;
use crate::limits::short_name;
use crate::refused::{Refused, RefusedOf, StartRefusal};
use crate::{Code, ComputeEach, Door, Gone, HoldsMachine, Wired};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::fmt;
use state_graph::Machine;

/// Everything one call did.
pub struct Report<A: Door> {
    /// What the app handed to the outside world, in order.
    pub out: Vec<A::Out>,
    /// How many queue items ran: a start, a restore, an edit, a message to one id, a `send`
    /// and each message it turned into.
    pub steps: usize,
    /// `None`, or one sentence that names the limit that stopped the call and what hit it. When
    /// it is `Some`, the machines are as the steps before the stop left them, nothing is rolled
    /// back, and the program is usable. A stop is a bug in the app, not something the library
    /// repairs.
    pub stopped: Option<String>,
    /// How many items were waiting in the queue and were thrown away at the stop. Items a limit
    /// refused to add are not in it: they were never queued.
    pub dropped: usize,
    /// How many times a machine was asked whether it still lives (`lives_while`, or a need that
    /// was missing) during the call, all sweeps together. It shows how much work a change cost:
    /// a change asks only the machines that read what changed.
    pub life_checks: usize,
    /// The events of a `send_all` that were not run because of a stop, in order. The event
    /// whose round stopped is not among them, and its work is partly done: it is the event
    /// just before the first one in `not_run`. Send these again after fixing the cause.
    pub not_run: Vec<A::Event>,
    /// The values (`Compute`) whose output at the end of the call differs from the output at
    /// its start, by name, in the order they are worked out. For `send_all` the call is the
    /// whole list of events. A value that changed and changed back is not listed; no value is
    /// worked out in a call that added, moved, edited and removed nothing.
    pub computed_changed: Vec<&'static str>,
    refusals: Vec<RefusedEntry>,
    lists: Vec<(TypeId, Box<dyn List>)>,
    /// The machines whose value of one `ComputeEach` changed, by the type of the value.
    each: Vec<(TypeId, Box<dyn EachChanged>)>,
}

/// One refusal in the list of the whole call: which type of machine, which id, and the full code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedEntry {
    /// The short name of the machine's struct, as the report prints it.
    pub machine: &'static str,
    /// The id of the machine, as `Debug` prints it.
    pub id: String,
    /// The full code: `namespace.reason` for an input (`setup.screen.not_offered`), and
    /// `wiring.start.reason` for a start.
    pub code: &'static str,
}

impl fmt::Display for RefusedEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.machine, self.id, self.code)
    }
}

/// The ids of machines whose value of one `ComputeEach` changed, with the type erased.
trait EachChanged: Any + Send + fmt::Debug {
    fn name(&self) -> &'static str;
}

struct Changed<I> {
    name: &'static str,
    ids: Vec<I>,
}

impl<I: fmt::Debug> fmt::Debug for Changed<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.ids.fmt(f)
    }
}

impl<I: fmt::Debug + Send + 'static> EachChanged for Changed<I> {
    fn name(&self) -> &'static str {
        self.name
    }
}

/// What happened to the machines of one type.
pub(crate) struct Lists<T: HoldsMachine> {
    pub(crate) added: Vec<T::Id>,
    pub(crate) restored: Vec<T::Id>,
    pub(crate) refused: Vec<(T::Id, RefusedOf<T>)>,
    pub(crate) ignored: Vec<(Option<T::Id>, &'static str)>,
    pub(crate) gone: Vec<(Option<T::Id>, &'static dyn Code)>,
    pub(crate) moved: Vec<T::Id>,
    pub(crate) edited: Vec<T::Id>,
    pub(crate) broken: Vec<Option<T::Id>>,
    pub(crate) removed: Vec<T::Id>,
}

/// A type's lists with the type erased, so one report can hold the lists of every type.
trait List: Any + Send + fmt::Debug {
    fn name(&self) -> &'static str;
    fn is_empty(&self) -> bool;
    /// Whether a machine of this type went in, moved, was edited or went out.
    fn changed_machines(&self) -> bool;
}

impl<T: HoldsMachine> Default for Lists<T> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            restored: Vec::new(),
            refused: Vec::new(),
            ignored: Vec::new(),
            gone: Vec::new(),
            moved: Vec::new(),
            edited: Vec::new(),
            broken: Vec::new(),
            removed: Vec::new(),
        }
    }
}

impl<T: HoldsMachine> fmt::Debug for Lists<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        if !self.added.is_empty() {
            map.entry(&format_args!("added"), &self.added);
        }
        if !self.restored.is_empty() {
            map.entry(&format_args!("restored"), &self.restored);
        }
        if !self.refused.is_empty() {
            map.entry(&format_args!("refused"), &self.refused);
        }
        if !self.ignored.is_empty() {
            map.entry(&format_args!("ignored"), &self.ignored);
        }
        if !self.gone.is_empty() {
            map.entry(&format_args!("gone"), &self.gone);
        }
        if !self.moved.is_empty() {
            map.entry(&format_args!("moved"), &self.moved);
        }
        if !self.edited.is_empty() {
            map.entry(&format_args!("edited"), &self.edited);
        }
        if !self.broken.is_empty() {
            map.entry(&format_args!("broken"), &self.broken);
        }
        if !self.removed.is_empty() {
            map.entry(&format_args!("removed"), &self.removed);
        }
        map.finish()
    }
}

impl<T: HoldsMachine> List for Lists<T> {
    fn name(&self) -> &'static str {
        short_name::<T>()
    }

    fn changed_machines(&self) -> bool {
        !(self.added.is_empty()
            && self.restored.is_empty()
            && self.moved.is_empty()
            && self.edited.is_empty()
            && self.removed.is_empty())
    }

    fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.restored.is_empty()
            && self.refused.is_empty()
            && self.ignored.is_empty()
            && self.gone.is_empty()
            && self.moved.is_empty()
            && self.edited.is_empty()
            && self.broken.is_empty()
            && self.removed.is_empty()
    }
}

impl<A: Door> Report<A> {
    pub(crate) fn new() -> Self {
        Self {
            out: Vec::new(),
            steps: 0,
            stopped: None,
            dropped: 0,
            life_checks: 0,
            not_run: Vec::new(),
            computed_changed: Vec::new(),
            refusals: Vec::new(),
            lists: Vec::new(),
            each: Vec::new(),
        }
    }

    /// Whether any machine went in, moved, was edited or went out in this call: only then can
    /// a value differ.
    pub(crate) fn changed_machines(&self) -> bool {
        self.lists.iter().any(|(_, list)| list.changed_machines())
    }

    fn lists<T: HoldsMachine>(&self) -> Option<&Lists<T>> {
        let wanted = TypeId::of::<T>();
        let (_, list) = self.lists.iter().find(|(id, _)| *id == wanted)?;
        let any: &dyn Any = &**list;
        any.downcast_ref()
    }

    pub(crate) fn lists_mut<T: HoldsMachine>(&mut self) -> &mut Lists<T> {
        let wanted = TypeId::of::<T>();
        let at = match self.lists.iter().position(|(id, _)| *id == wanted) {
            Some(at) => at,
            None => {
                self.lists.push((wanted, Box::new(Lists::<T>::default())));
                self.lists.len() - 1
            }
        };
        let any: &mut dyn Any = &mut *self.lists[at].1;
        match any.downcast_mut() {
            Some(lists) => lists,
            None => unreachable!("a report list is filed under the type id of its machine"),
        }
    }

    /// A start of a machine of type `T` was refused.
    pub(crate) fn refuse_start<T: HoldsMachine>(&mut self, id: T::Id, why: StartRefusal) {
        self.refuse::<T>(id, Refused::Start(why));
    }

    /// A machine of type `T` refused an input.
    pub(crate) fn refuse_input<T: HoldsMachine>(
        &mut self,
        id: T::Id,
        why: <T::Machine as Machine>::Refusal,
    ) {
        self.refuse::<T>(id, Refused::Input(why));
    }

    fn refuse<T: HoldsMachine>(
        &mut self,
        id: T::Id,
        why: Refused<<T::Machine as Machine>::Refusal>,
    ) {
        self.refusals.push(RefusedEntry {
            machine: short_name::<T>(),
            id: format!("{id:?}"),
            code: why.code(),
        });
        self.lists_mut::<T>().refused.push((id, why));
    }

    /// A message found no machine. `id` is `None` when the word means one machine and there is
    /// none to name. Without a `Gone` the sender said it cannot be missing: it is `broken`.
    pub(crate) fn missing<T: HoldsMachine>(&mut self, id: Option<T::Id>, gone: Option<Gone>) {
        match gone {
            Some(Gone::Ignore(why)) => self.lists_mut::<T>().ignored.push((id, why)),
            Some(Gone::Report(code)) => self.lists_mut::<T>().gone.push((id, code)),
            None => self.lists_mut::<T>().broken.push(id),
        }
    }

    /// A message to a machine of type `T` that was not there, though the sender said it cannot
    /// be missing (`send`). `None` is a word for one machine that found none. This is rare and
    /// not always a mistake in this library: a machine may be started while what it needs is
    /// not there (a lease whose call was refused, say), and its effect can send before the
    /// sweep at the end of the round ends it. Such a machine is in `removed` of the same
    /// report. It is also listed when the target is started later in the same round than the
    /// send, which is no bug either: the send ran before the start.
    pub fn broken<T: Wired<A>>(&self) -> &[Option<T::Id>] {
        self.lists::<T>().map_or(&[], |lists| &lists.broken)
    }

    /// The ids of the machines whose value of `C` (`ComputeEach`) is new or differs from the one
    /// at the start of the call, and that are still there, in id order. A machine added in this
    /// call is listed even when its id was used before and the value came out the same. A
    /// machine that went away is in `removed` and has no value.
    pub fn each_changed<C: ComputeEach<A>>(&self) -> &[<C::Of as HoldsMachine>::Id]
    where
        A: HasComputedEach<C>,
    {
        let wanted = TypeId::of::<C>();
        let Some((_, list)) = self.each.iter().find(|(id, _)| *id == wanted) else {
            return &[];
        };
        let any: &dyn Any = &**list;
        any.downcast_ref::<Changed<<C::Of as HoldsMachine>::Id>>()
            .map_or(&[], |changed| &changed.ids)
    }

    pub(crate) fn keep_each_changed<C: ComputeEach<A>>(
        &mut self,
        name: &'static str,
        ids: Vec<<C::Of as HoldsMachine>::Id>,
    ) {
        if !ids.is_empty() {
            self.each
                .push((TypeId::of::<C>(), Box::new(Changed { name, ids })));
        }
    }

    /// The ids of machines of type `T` that ended in this call, in the order they were removed:
    /// the machine was out of the app before its `on_end` ran.
    pub fn removed<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.removed)
    }

    /// The ids of machines of type `T` that went in (started or restored), in order.
    pub fn added<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.added)
    }

    /// The ids of machines of type `T` that were put back from saved state, in order.
    pub fn restored<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.restored)
    }

    /// Messages and edits for a machine of type `T` that was not there and was expected not to
    /// be: the id and the reason the sender gave.
    pub fn ignored<T: Wired<A>>(&self) -> &[(Option<T::Id>, &'static str)] {
        self.lists::<T>().map_or(&[], |lists| &lists.ignored)
    }
    /// Messages and edits for a machine of type `T` that was not there, with the code the
    /// sender chose. Act on `code()`, never on text.
    pub fn gone<T: Wired<A>>(&self) -> &[(Option<T::Id>, &'static dyn Code)] {
        self.lists::<T>().map_or(&[], |lists| &lists.gone)
    }
    /// The ids of machines of type `T` whose state or shared data changed, in order. An input
    /// that was refused or left the machine as it was is not listed.
    pub fn moved<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.moved)
    }
    /// The ids of structs of type `T` whose data was edited, in order.
    pub fn edited<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.edited)
    }

    /// The machines of type `T` that refused, in order, each with the machine's own refusal: an
    /// input it turned down (`Refused::Input`, the `Refusal` that its `machine!` wrote) or a start
    /// the program refused (`Refused::Start`, one of `StartRefusal`). Match on it; the full code
    /// is `code()`.
    pub fn refused<T: Wired<A>>(&self) -> &[(T::Id, RefusedOf<T>)] {
        self.lists::<T>().map_or(&[], |lists| &lists.refused)
    }

    /// Every refusal of the call, of all types of machine, in the order they happened, each with
    /// its full code. It is an owned line of text for each refusal, so a flow can show or log them
    /// without naming a type; to match on a refusal, use [`refused`](Self::refused).
    pub fn all_refused(&self) -> &[RefusedEntry] {
        &self.refusals
    }
}

impl<A: Door> fmt::Debug for Report<A>
where
    A::Out: fmt::Debug,
    A::Event: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut report = f.debug_struct("Report");
        if !self.out.is_empty() {
            report.field("out", &self.out);
        }
        if let Some(stopped) = &self.stopped {
            report.field("stopped", stopped);
        }
        if self.dropped > 0 {
            report.field("dropped", &self.dropped);
        }
        if !self.not_run.is_empty() {
            report.field("not_run", &self.not_run);
        }
        if !self.computed_changed.is_empty() {
            report.field("computed_changed", &self.computed_changed);
        }
        for (_, list) in &self.lists {
            if !list.is_empty() {
                report.field(list.name(), list);
            }
        }
        for (_, changed) in &self.each {
            report.field(changed.name(), changed);
        }
        report.finish()
    }
}
