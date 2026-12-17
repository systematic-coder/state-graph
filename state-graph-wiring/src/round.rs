use crate::limits::{Caps, Limits};
use crate::outbox::Item;
use crate::versions::Versions;
use crate::which::Who;
use crate::{Door, Outbox, Outside, Report};
use alloc::collections::VecDeque;
use alloc::string::String;

/// What a queue item may touch besides the app.
pub(crate) struct Core<'a, A: Door> {
    pub(crate) report: &'a mut Report<A>,
    pub(crate) versions: &'a mut Versions,
    pub(crate) queue: VecDeque<Item<A>>,
    pub(crate) limits: Limits,
}

impl<A: Door> Core<'_, A> {
    /// Takes over what a handler pushed: its items to the back of the queue, its outputs to the
    /// report. What a message causes therefore runs after everything already waiting.
    pub(crate) fn take<Me: Who>(&mut self, outbox: Outbox<A, Me>) {
        let (items, out) = outbox.into_parts();
        self.queue.extend(items);
        self.report.out.extend(out);
    }

    /// Stops the round: this is the one place a limit is recorded. The first reason stays; the
    /// round ends after the item that is running (see `run`), and `end_after_stop` leaves the
    /// state a stop promises.
    pub(crate) fn stop(&mut self, why: String) {
        if self.report.stopped.is_none() {
            self.report.stopped = Some(why);
        }
    }

    /// What a stop leaves behind: everything still waiting is thrown away and counted.
    fn end_after_stop(&mut self) {
        self.report.dropped += self.queue.len();
        self.queue = VecDeque::new();
    }

    /// Puts the messages that a `send` turned into at the front, in the order given, so that
    /// they run before anything the sender pushed after it.
    pub(crate) fn put_first(&mut self, items: impl DoubleEndedIterator<Item = Item<A>>) {
        for item in items.rev() {
            self.queue.push_front(item);
        }
    }
}

/// One round: the door runs, then the queue runs until it is empty. The order is: door, queue to
/// empty (ending early at a stop), report. Only this function decides order.
pub(crate) fn run<A: Door>(
    app: &mut A,
    versions: &mut Versions,
    report: &mut Report<A>,
    caps: Caps,
    door: impl FnOnce(&mut Outbox<A, Outside>),
) {
    let mut outbox = Outbox::new(());
    door(&mut outbox);
    let mut core = Core {
        report,
        versions,
        queue: VecDeque::new(),
        limits: Limits::new(caps),
    };
    core.take(outbox);
    while let Some(item) = core.queue.pop_front() {
        core.report.steps += 1;
        item(app, &mut core);
        if core.report.stopped.is_some() {
            core.end_after_stop();
            break;
        }
    }
}
