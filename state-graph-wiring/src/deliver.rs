//! The one place a machine is stepped, so that anything watching steps has one door to hook.
use crate::limits::short_name;
use crate::outbox::{InputOf, Item, Step};
use crate::private::{CanWire, Store};
use crate::round::Core;
use crate::which::Who;
use crate::{Door, Gone, Outbox, Wired};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use core::marker::PhantomData;
use state_graph::{Applied, Machine, NoGiven};

/// One input on its way to one machine. `gone` is `None` for a target that cannot be missing.
pub(crate) fn message<A, T, Me>(
    id: T::Id,
    input: InputOf<T>,
    gone: Option<Gone>,
    sender: Me::MyId,
) -> Item<A>
where
    A: Door + Store<T>,
    T: Wired<A>,
    Me: Who,
{
    Box::new(Message::<A, T, Me> {
        id,
        input,
        gone,
        sender,
        app: PhantomData,
    })
}

struct Message<A: Door + Store<T>, T: Wired<A>, Me: Who> {
    id: T::Id,
    input: InputOf<T>,
    gone: Option<Gone>,
    sender: Me::MyId,
    app: PhantomData<fn(&mut A)>,
}

impl<A, T, Me> Step<A> for Message<A, T, Me>
where
    A: Door + Store<T>,
    T: Wired<A>,
    Me: Who,
{
    fn run(self: Box<Self>, app: &mut A, core: &mut Core<'_, A>) {
        let Self {
            id,
            input,
            gone,
            sender,
            ..
        } = *self;
        deliver::<A, T, Me>(app, core, id, input, gone, sender);
    }

    fn describe(&self) -> String {
        format!(
            "{} {:?} sending {} to {} {:?}",
            Me::name(&self.sender),
            self.sender,
            <T::Machine as Machine>::input_name(&self.input),
            short_name::<T>(),
            self.id
        )
    }
}

fn deliver<A, T, Me>(
    app: &mut A,
    core: &mut Core<'_, A>,
    id: T::Id,
    input: InputOf<T>,
    gone: Option<Gone>,
    sender: Me::MyId,
) where
    A: Door + Store<T>,
    T: Wired<A>,
    Me: Who,
{
    if Me::COUNTS {
        let name = <T::Machine as Machine>::input_name(&input);
        if let Err(why) = core.limits.admit_repeat::<Me, T>(&sender, &id, name) {
            core.stop(why);
            return;
        }
    }
    let machines: &mut crate::Machines<T> = app.store_mut();
    let Some(machine) = machines.machine_mut(&id) else {
        // A `send` to a machine that cannot be missing has no `Gone`. Its target cannot go while
        // the message waits: machines are removed only when the queue is empty, and a `send`
        // picks its machines when it is reached and runs them before anything else. What can
        // happen is a target that was never there (a machine started without what it needs),
        // and that is listed as `broken`.
        core.report.missing::<T>(Some(id), gone);
        return;
    };
    let before = machine.clone();
    match machine.step().apply_with(&input, &NoGiven) {
        Applied::Moved { effects } => {
            if !<T::Machine as CanWire>::same(before.get(), machine.get()) {
                machines.machine_changed(core.versions, &id);
                core.report.lists_mut::<T>().moved.push(id.clone());
            }
            for effect in effects {
                let mut outbox = Outbox::<A, T>::new(id.clone());
                if let Some(value) = machines.get(&id) {
                    value.on_effect(&id, &mut outbox, effect);
                }
                core.take(outbox);
                if core.report.stopped.is_some() {
                    break;
                }
            }
        }
        Applied::Refused { reason } => {
            let name = <T::Machine as Machine>::refusal_name(&reason);
            core.report.lists_mut::<T>().refused.push((id, name));
        }
        Applied::Unchanged => {}
    }
}
