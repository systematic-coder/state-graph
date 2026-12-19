use crate::compute::{
    value_of, values_of, Compute, ComputeEach, HasComputed, HasComputedEach, Values,
};
use crate::limits::Caps;
use crate::round::run;
use crate::sweep::Plan;
use crate::{Door, HasMachines, HoldsMachine, Machines, Outbox, Outside, Report};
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
    values: Values,
    caps: Caps,
    plan: Arc<Plan<A>>,
}

impl<A: Door + Default> Program<A> {
    /// A program with no machines.
    pub fn new() -> Self {
        let plan = Arc::new(A::__derive_only_plan());
        let app = A::default();
        let mut values = plan.empty_values();
        plan.refresh_values(&app, &mut values, &mut Report::new());
        Self {
            app,
            values,
            caps: Caps::default(),
            plan,
        }
    }

    /// A program built from saved machines: one full round whose door is `restore`, so the
    /// program is in its finished state before the first event. No effect runs for a restored
    /// machine.
    pub fn restored(
        facts: &A::Facts,
        restore: impl FnOnce(&mut Outbox<A, Outside>),
    ) -> (Self, Report<A>) {
        let mut program = Self::new();
        let mut report = Report::new();
        run(
            &program.plan.clone(),
            &mut program.app,
            facts,
            &mut report,
            program.caps,
            &mut |_, _, _| {},
            restore,
        );
        program.refresh(&mut report);
        (program, report)
    }
}

impl<A: Door + Default> Default for Program<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Door> Program<A> {
    /// Runs one round for the event. `facts` is what the host knows now; machines that read it
    /// are asked whether they live. It is read in this call and not kept.
    pub fn send(&mut self, facts: &A::Facts, event: A::Event) -> Report<A> {
        self.send_all(facts, [event])
    }

    /// Runs one round with no event, to ask the machines that read the facts again after the
    /// facts changed.
    pub fn settle(&mut self, facts: &A::Facts) -> Report<A> {
        let mut report = Report::new();
        run(
            &self.plan.clone(),
            &mut self.app,
            facts,
            &mut report,
            self.caps,
            &mut |_, _, _| {},
            |_| {},
        );
        self.refresh(&mut report);
        report
    }

    /// Runs one round for each event, in turn, and gives one report for all of them.
    pub fn send_all(
        &mut self,
        facts: &A::Facts,
        events: impl IntoIterator<Item = A::Event>,
    ) -> Report<A> {
        self.send_all_watching(facts, events, &mut |_, _, _| {})
    }

    /// Like `send_all`, and `watch` is called with the app and the report so far before every
    /// item of the queue runs and before and after every sweep, so a test can compare the app
    /// at each of those moments with its own model. For tests; not part of the API.
    #[doc(hidden)]
    pub fn send_all_watching(
        &mut self,
        facts: &A::Facts,
        events: impl IntoIterator<Item = A::Event>,
        watch: &mut dyn FnMut(Moment, &A, &Report<A>),
    ) -> Report<A> {
        let mut report = Report::new();
        let mut events = events.into_iter();
        while let Some(event) = events.next() {
            run(
                &self.plan.clone(),
                &mut self.app,
                facts,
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
        self.refresh(&mut report);
        report
    }

    /// Works the values out again when the call changed a machine, after the last sweep and
    /// also when a limit stopped the call.
    fn refresh(&mut self, report: &mut Report<A>) {
        if report.changed_machines() {
            self.plan
                .refresh_values(&self.app, &mut self.values, report);
        }
    }

    /// The value `C`, as worked out at the end of the last call. It is right before the first
    /// event, and after `restored`.
    pub fn value<C>(&self) -> &C::Out
    where
        C: Compute<A>,
        A: HasComputed<C>,
    {
        match self.values.get::<C::Out>(<A as HasComputed<C>>::AT) {
            Some(out) => out,
            None => unreachable!("every value is worked out when the program is built"),
        }
    }

    /// The value of `C` for the machine with this id, as worked out at the end of the last call.
    /// `None` only when there is no such machine.
    pub fn value_of<C>(&self, id: &<C::Of as HoldsMachine>::Id) -> Option<&C::Out>
    where
        C: ComputeEach<A>,
        A: HasComputedEach<C>,
    {
        value_of::<A, C>(&self.values, id)
    }

    /// The values of `C` of every machine, in id order.
    pub fn values_of<C>(&self) -> impl Iterator<Item = (&<C::Of as HoldsMachine>::Id, &C::Out)>
    where
        C: ComputeEach<A>,
        A: HasComputedEach<C>,
    {
        values_of::<A, C>(&self.values)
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

    /// All machines of type `T`, for code that is generic over the machine type.
    pub fn machines<T: HoldsMachine>(&self) -> &Machines<T>
    where
        A: HasMachines<T>,
    {
        self.app.machines()
    }

    /// Checks the whole app from scratch, without the sweep's log or marks: every machine has
    /// what it needs and says it lives, and no machine is marked to end. `Err` says which
    /// machine breaks it. For tests; not part of the API.
    #[doc(hidden)]
    pub fn audit(&self, facts: &A::Facts) -> Result<(), String> {
        self.plan.audit(&self.app, facts)
    }
}

impl<A: Door + Clone> Clone for Program<A> {
    fn clone(&self) -> Self {
        Self {
            app: self.app.clone(),
            values: self.values.clone(),
            caps: self.caps,
            plan: self.plan.clone(),
        }
    }
}
