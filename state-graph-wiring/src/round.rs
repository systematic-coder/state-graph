use crate::outbox::Item;
use crate::versions::Versions;
use crate::{Door, Outbox, Outside, Report};
use alloc::collections::VecDeque;

/// What a queue item may touch besides the app.
pub(crate) struct Core<'a, A: Door> {
    pub(crate) report: &'a mut Report<A>,
    pub(crate) versions: &'a mut Versions,
}

/// One round: the door runs, then the queue runs until it is empty. The order is: door, queue to
/// empty, report. Only this function decides order.
pub(crate) fn run<A: Door>(
    app: &mut A,
    versions: &mut Versions,
    report: &mut Report<A>,
    door: impl FnOnce(&mut Outbox<A, Outside>),
) {
    let mut outbox = Outbox::new();
    door(&mut outbox);
    let mut queue: VecDeque<Item<A>> = outbox.into_items().into();
    let mut core = Core { report, versions };
    while let Some(item) = queue.pop_front() {
        item(app, &mut core);
    }
}
