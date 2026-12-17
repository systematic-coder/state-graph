use crate::{Door, HoldsMachine, Wired};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::fmt;

/// Everything one call did.
pub struct Report<A: Door> {
    /// What the app handed to the outside world, in order.
    pub out: Vec<A::Out>,
    lists: Vec<(TypeId, Box<dyn List>)>,
}

/// What happened to the machines of one type.
pub(crate) struct Lists<T: HoldsMachine> {
    pub(crate) added: Vec<T::Id>,
    pub(crate) restored: Vec<T::Id>,
    pub(crate) refused: Vec<(T::Id, &'static str)>,
}

/// A type's lists with the type erased, so one report can hold the lists of every type.
trait List: Any + Send + fmt::Debug {
    fn name(&self) -> &'static str;
    fn is_empty(&self) -> bool;
}

impl<T: HoldsMachine> Default for Lists<T> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            restored: Vec::new(),
            refused: Vec::new(),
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
        map.finish()
    }
}

impl<T: HoldsMachine> List for Lists<T> {
    fn name(&self) -> &'static str {
        let full = core::any::type_name::<T>();
        full.rsplit("::").next().unwrap_or(full)
    }

    fn is_empty(&self) -> bool {
        self.added.is_empty() && self.restored.is_empty() && self.refused.is_empty()
    }
}

impl<A: Door> Report<A> {
    pub(crate) fn new() -> Self {
        Self {
            out: Vec::new(),
            lists: Vec::new(),
        }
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

    /// The ids of machines of type `T` that went in (started or restored), in order.
    pub fn added<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.added)
    }

    /// The ids of machines of type `T` that were put back from saved state, in order.
    pub fn restored<T: Wired<A>>(&self) -> &[T::Id] {
        self.lists::<T>().map_or(&[], |lists| &lists.restored)
    }

    /// The ids of machines of type `T` whose start or restore was refused, with the reason.
    pub fn refused<T: Wired<A>>(&self) -> &[(T::Id, &'static str)] {
        self.lists::<T>().map_or(&[], |lists| &lists.refused)
    }
}

impl<A: Door> fmt::Debug for Report<A>
where
    A::Out: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut report = f.debug_struct("Report");
        if !self.out.is_empty() {
            report.field("out", &self.out);
        }
        for (_, list) in &self.lists {
            if !list.is_empty() {
                report.field(list.name(), list);
            }
        }
        report.finish()
    }
}
