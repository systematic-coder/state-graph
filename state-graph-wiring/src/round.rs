use crate::limits::{Caps, Limits};
use crate::outbox::Item;
use crate::sweep::Plan;
use crate::versions::Versions;
use crate::which::Who;
use crate::{Door, Nothing, Outbox, Outside, Report};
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
        if Me::COUNTS {
            for item in items {
                if !self.limits.admit_steps(1) {
                    let why = self.limits.steps_sentence(&item.describe());
                    self.stop(why);
                    break;
                }
                self.queue.push_back(item);
            }
        } else {
            self.queue.extend(items);
        }
        self.report.out.extend(out);
    }

    /// Stops the round: this is the one place a limit is recorded. Whoever stops returns at
    /// once and the step that was running adds nothing more, so one item causes one stop; the
    /// round ends after that item (see `run`).
    pub(crate) fn stop(&mut self, why: String) {
        self.report.stopped = Some(why);
    }

    /// What a stop leaves behind: everything still waiting in the queue is counted as dropped
    /// and thrown away.
    fn end_after_stop(&mut self) {
        self.report.dropped += self.queue.len();
        self.queue.clear();
    }

    /// Takes over what an ending machine's `on_end` pushed. Its messages count against the
    /// limits like any other, with the ending machine as the sender, so machines that end and
    /// start each other forever are stopped. After a stop they are thrown away and counted
    /// as dropped; its outputs are kept.
    pub(crate) fn take_ending(&mut self, outbox: Outbox<A, Nothing>) {
        if self.report.stopped.is_some() {
            let (items, out) = outbox.into_parts();
            self.report.dropped += items.len();
            self.report.out.extend(out);
        } else {
            self.take(outbox);
        }
    }

    /// Puts the messages that a `send` turned into at the front, in the order given, so that
    /// they run before anything the sender pushed after it.
    ///
    /// For a machine's `send` the list counts against the step limit before any message is
    /// built; if it does not fit, none of it is queued and the first message is built only to
    /// name it in the sentence.
    pub(crate) fn put_first<Me: Who>(
        &mut self,
        mut items: impl ExactSizeIterator<Item = Item<A>> + DoubleEndedIterator,
    ) {
        if Me::COUNTS && !self.limits.admit_steps(items.len()) {
            let last = items.next().map(|item| item.describe()).unwrap_or_default();
            let why = self.limits.steps_sentence(&last);
            self.stop(why);
            return;
        }
        for item in items.rev() {
            self.queue.push_front(item);
        }
    }
}

/// One round: the door runs; then the queue runs to empty and the sweep ends the machines that
/// no longer live, over and over until a sweep removes nothing and the queue is empty; then the
/// report. After a stop the queue is thrown away and the sweep still runs until it removes
/// nothing: it cannot go on for ever, because nothing new is started once the queue is gone.
/// Only this function decides the order.
pub(crate) fn run<A: Door>(
    plan: &Plan<A>,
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
    loop {
        while let Some(item) = core.queue.pop_front() {
            core.report.steps += 1;
            item.run(app, &mut core);
            if core.report.stopped.is_some() {
                break;
            }
        }
        if core.report.stopped.is_some() {
            core.end_after_stop();
            // `Every` still shows machines that are marked, so what counts them ends one
            // sweep later: sweep until one removes nothing
            while plan.sweep(app, &mut core) > 0 {}
            break;
        }
        // a machine that reads `Every` sees the removed machines gone only in the next sweep,
        // and last messages may need another round: stop when a sweep removes nothing and
        // the queue is empty
        let removed = plan.sweep(app, &mut core);
        if removed == 0 && core.queue.is_empty() {
            break;
        }
    }
    plan.clear_logs(app);
}
