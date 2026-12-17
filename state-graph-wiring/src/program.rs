use crate::limits::Caps;
use crate::round::run;
use crate::sweep::Plan;
use crate::versions::Versions;
use crate::{Door, Outbox, Outside, Report};
use alloc::string::String;
use alloc::sync::Arc;

/// The moments a test can look at the app during a round. Not part of the API.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// An item of the queue is about to run.
    Item,
    BeforeSweep,
    AfterSweep,
}

/// The running app: it owns the app struct, runs its rounds and gives read-only access.
pub struct Program<A: Door> {
    app: A,
    versions: Versions,
    caps: Caps,
    plan: Arc<Plan<A>>,
}

impl<A: Door + Default> Program<A> {
    /// A program with no machines.
    pub fn new() -> Self {
        Self {
            app: A::default(),
            versions: Versions::default(),
            caps: Caps::default(),
            plan: Arc::new(A::__derive_only_plan()),
        }
    }

    /// A program built from saved machines: one full round whose door is `restore`, so the
    /// program is in its finished state before the first event. No effect runs for a restored
    /// machine.
    pub fn restored(restore: impl FnOnce(&mut Outbox<A, Outside>)) -> (Self, Report<A>) {
        let mut program = Self::new();
        let mut report = Report::new();
        run(
            &program.plan.clone(),
            &mut program.app,
            &mut program.versions,
            &mut report,
            program.caps,
            &mut |_, _, _| {},
            restore,
        );
        (program, report)
    }
}

impl<A: Door + Default> Default for Program<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Door> Program<A> {
    /// Runs one round for the event.
    pub fn send(&mut self, event: A::Event) -> Report<A> {
        self.send_all([event])
    }

    /// Runs one round for each event, in turn, and gives one report for all of them.
    pub fn send_all(&mut self, events: impl IntoIterator<Item = A::Event>) -> Report<A> {
        self.send_all_watching(events, &mut |_, _, _| {})
    }

    /// Like `send_all`, and `watch` is called with the app and the report so far before every
    /// item of the queue runs and before and after every sweep, so a test can compare the app
    /// at each of those moments with its own model. For tests; not part of the API.
    #[doc(hidden)]
    pub fn send_all_watching(
        &mut self,
        events: impl IntoIterator<Item = A::Event>,
        watch: &mut dyn FnMut(Moment, &A, &Report<A>),
    ) -> Report<A> {
        let mut report = Report::new();
        let mut events = events.into_iter();
        while let Some(event) = events.next() {
            run(
                &self.plan.clone(),
                &mut self.app,
                &mut self.versions,
                &mut report,
                self.caps,
                watch,
                |out| A::door(out, event),
            );
            if report.stopped.is_some() {
                report.not_run.extend(events);
                break;
            }
        }
        report
    }

    /// How many times one machine may send one kind of input to one machine in one round
    /// before the round is stopped. The default is 1,000. A program in which one machine
    /// really sends more than that many inputs of one kind to one target in one round raises it.
    pub fn cap_repeats(&mut self, most: usize) {
        self.caps.repeats = most;
    }

    /// How many items handlers may add to the queue in one round before it is stopped: every
    /// message or start a machine's handler pushes, and every message a machine's
    /// `send` turns into. The default is 1,000,000. What the door pushes does not count.
    pub fn cap_steps(&mut self, most: usize) {
        self.caps.steps = most;
    }

    /// How many machines of one type may be started in one round before it is stopped. The
    /// default is 10,000. Restored machines do not count.
    pub fn cap_spawns(&mut self, most: usize) {
        self.caps.spawns = most;
    }

    /// The app, for reading. Only the program changes it.
    pub fn app(&self) -> &A {
        &self.app
    }

    /// Checks the whole app from scratch, without the sweep's log or marks: every machine has
    /// what it needs and says it lives, and no machine is marked to end. `Err` says which
    /// machine breaks it. For tests; not part of the API.
    #[doc(hidden)]
    pub fn audit(&self) -> Result<(), String> {
        self.plan.audit(&self.app)
    }
}

impl<A: Door + Clone> Clone for Program<A> {
    fn clone(&self) -> Self {
        Self {
            app: self.app.clone(),
            versions: self.versions.clone(),
            caps: self.caps,
            plan: self.plan.clone(),
        }
    }
}
