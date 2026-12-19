//! Cases the sweep has to get right that the main domain does not reach: an id that ends and
//! starts again in one round, an edit that makes a machine's own check false, last words after
//! a stop, and needs where the one that decides is not the first.

use state_graph::NoShared;
use state_graph_wiring::*;

mod switch {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Flipped;
    state_graph::machine! {
        name: Switch;
        refusals: "sweep_cases.switch";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Flip }
        reactions { flipped -> Flipped; }
        start: Off;
        final: [];
        transitions { Off + Flip => On; On + Flip => Off; }
    }
    fn flipped(_: &Change<'_>) -> Vec<Flipped> {
        vec![Flipped]
    }
}

fn flip() -> switch::Input {
    switch::Input::Flip(switch::Flip)
}

fn off() -> switch::State {
    switch::State::Off(switch::Off)
}

fn is_off(machine: &Locked<switch::Switch>) -> bool {
    matches!(machine.get().state(), switch::State::Off(_))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot(pub u32);

/// An id that ends and is started again by what its ending sets going, twice in one round.
mod reuse {
    use super::*;

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Nest {
        machine: Locked<switch::Switch>,
    }
    /// Lives while it and the nest are off.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Egg {
        machine: Locked<switch::Switch>,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct World {
        nests: Machines<Nest>,
        eggs: Machines<Egg>,
    }

    impl Wired<World> for Nest {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            true
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, out: &mut Outbox<World, Self>, _: switch::Effect) {
            out.spawn::<Egg>(Slot(1), off(), NoShared, |machine| Egg { machine });
        }
    }
    impl Wired<World> for Egg {
        type Needs = Unique<Nest>;
        fn lives_while(&self, nest: &Nest) -> bool {
            is_off(&self.machine) && is_off(&nest.machine)
        }
        type StartedBy = Nest;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<World, Self>, _: switch::Effect) {}
        fn on_end(&self, _: &Slot, out: &mut Outbox<World, Nothing>) {
            out.send_maybe::<Unique<Nest>>(flip(), Gone::Ignore("no nest"));
        }
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Start,
        FlipEgg,
    }
    impl Door for World {
        type Facts = ();
        type Event = Do;
        type Out = ();
        fn door(out: &mut Outbox<World, Outside>, event: Do) {
            match event {
                Do::Start => {
                    out.spawn::<Nest>(Slot(1), off(), NoShared, |machine| Nest { machine });
                    // the nest goes on and starts an egg that ends at once; its last words
                    // put the nest back and the next egg stays
                    out.send_to::<Nest>(Slot(1), flip(), Gone::Ignore("no nest"));
                }
                Do::FlipEgg => out.send_to::<Egg>(Slot(1), flip(), Gone::Ignore("no egg")),
            }
        }
    }

    #[test]
    fn an_id_can_end_and_start_again_through_last_words_a_message_an_effect_and_a_start() {
        let mut program = Program::<World>::new();
        let _ = program.send(&(), Do::Start);
        // the egg goes on and ends; its last words flip the nest; the nest's effect starts an
        // egg with the same id, which ends at once because the nest is on; its last words flip
        // the nest back, and the egg that starts then stays
        let report = program.send(&(), Do::FlipEgg);
        assert_eq!(report.removed::<Egg>(), [Slot(1), Slot(1)]);
        assert_eq!(report.added::<Egg>(), [Slot(1), Slot(1)]);
        assert_eq!(report.moved::<Nest>(), [Slot(1), Slot(1)]);
        assert!(report.stopped.is_none());
        match program.app().eggs.get(&Slot(1)) {
            Some(egg) => assert!(is_off(&egg.machine)),
            None => panic!("the last egg ended"),
        }
        assert!(program.audit(&()).is_ok());
    }
}

/// Data beside the machine decides whether the machine lives, and only the door can change it.
mod edited {
    use super::*;

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Tag {
        machine: Locked<switch::Switch>,
        label: u32,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct Board {
        tags: Machines<Tag>,
    }

    impl Wired<Board> for Tag {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            self.label < 5
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Board, Self>, _: switch::Effect) {}
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Put(u32),
        Relabel(u32, u32),
    }
    impl Door for Board {
        type Facts = ();
        type Event = Do;
        type Out = ();
        fn door(out: &mut Outbox<Board, Outside>, event: Do) {
            match event {
                Do::Put(id) => out.restore(
                    Slot(id),
                    Tag {
                        machine: Locked::at(off(), NoShared),
                        label: 0,
                    },
                ),
                Do::Relabel(id, label) => {
                    out.edit::<Tag>(Slot(id), Gone::Ignore("no tag"), move |tag| {
                        tag.label = label;
                    })
                }
            }
        }
    }

    #[test]
    fn an_edit_that_makes_its_own_check_false_ends_the_machine() {
        let mut program = Program::<Board>::new();
        let _ = program.send_all(&(), [Do::Put(1), Do::Put(2)]);
        let report = program.send(&(), Do::Relabel(1, 3));
        assert!(report.removed::<Tag>().is_empty());
        let report = program.send(&(), Do::Relabel(1, 9));
        assert_eq!(report.edited::<Tag>(), [Slot(1)]);
        assert_eq!(report.removed::<Tag>(), [Slot(1)]);
        assert_eq!(program.app().tags.len(), 1);
        assert!(program.audit(&()).is_ok());
    }
}

/// A machine that ends in a round a limit has stopped still says its last words, and what they
/// cause is thrown away.
mod after_a_stop {
    use super::*;

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Bell {
        machine: Locked<switch::Switch>,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct Tower {
        bells: Machines<Bell>,
    }

    impl Wired<Tower> for Bell {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            is_off(&self.machine)
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, out: &mut Outbox<Tower, Self>, _: switch::Effect) {
            out.send_to::<Bell>(Slot(2), flip(), Gone::Ignore("no bell"));
        }
        fn on_end(&self, id: &Slot, out: &mut Outbox<Tower, Nothing>) {
            out.emit(format!("bell {} ended", id.0));
            out.send_to::<Bell>(Slot(2), flip(), Gone::Ignore("no bell"));
        }
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Put(u32),
        Ring(u32),
    }
    impl Door for Tower {
        type Facts = ();
        type Event = Do;
        type Out = String;
        fn door(out: &mut Outbox<Tower, Outside>, event: Do) {
            match event {
                Do::Put(id) => {
                    out.spawn::<Bell>(Slot(id), off(), NoShared, |machine| Bell { machine })
                }
                Do::Ring(id) => out.send_to::<Bell>(Slot(id), flip(), Gone::Ignore("no bell")),
            }
        }
    }

    #[test]
    fn last_words_are_kept_after_a_stop_and_what_they_cause_is_not() {
        let mut program = Program::<Tower>::new();
        let _ = program.send_all(&(), [Do::Put(1), Do::Put(2)]);
        program.cap_steps(0);
        // bell 1 goes on and its effect's message hits the limit; bell 1 still ends
        let report = program.send(&(), Do::Ring(1));
        assert!(report.stopped.is_some());
        assert_eq!(report.removed::<Bell>(), [Slot(1)]);
        assert_eq!(report.out, ["bell 1 ended"]);
        assert!(report.moved::<Bell>() == [Slot(1)]);
        assert_eq!(program.app().bells.len(), 1);
        assert!(program.audit(&()).is_ok());
    }
}

/// The need that decides is the second or the third one of a tuple.
mod deciding_need {
    use super::*;

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Hub {
        machine: Locked<switch::Switch>,
    }
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Panel {
        machine: Locked<switch::Switch>,
    }
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Lamp {
        machine: Locked<switch::Switch>,
    }
    /// Lives while the panel is off and fewer than two lamps are on.
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Dial {
        machine: Locked<switch::Switch>,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct Room {
        hubs: Machines<Hub>,
        panels: Machines<Panel>,
        lamps: Machines<Lamp>,
        dials: Machines<Dial>,
    }

    macro_rules! plain {
        ($($name:ident),*) => {$(
            impl Wired<Room> for $name {
                type Needs = Nothing;
                fn lives_while(&self, (): ()) -> bool {
                    true
                }
                type StartedBy = Outside;
                fn on_effect(&self, _: &Slot, _: &mut Outbox<Room, Self>, _: switch::Effect) {}
            }
        )*};
    }
    plain!(Hub, Panel, Lamp);

    impl Wired<Room> for Dial {
        type Needs = (Unique<Hub>, SameId<Panel>, Every<Lamp>);
        fn lives_while(&self, (_, panel, lamps): (&Hub, &Panel, &Machines<Lamp>)) -> bool {
            is_off(&panel.machine)
                && lamps
                    .iter()
                    .filter(|(_, lamp)| !is_off(&lamp.machine))
                    .count()
                    < 2
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Room, Self>, _: switch::Effect) {}
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Start,
        FlipPanel,
        FlipLamp(u32),
        EndHub,
    }
    impl Door for Room {
        type Facts = ();
        type Event = Do;
        type Out = ();
        fn door(out: &mut Outbox<Room, Outside>, event: Do) {
            match event {
                Do::Start => {
                    out.spawn::<Hub>(Slot(1), off(), NoShared, |machine| Hub { machine });
                    out.spawn::<Panel>(Slot(1), off(), NoShared, |machine| Panel { machine });
                    out.spawn::<Lamp>(Slot(1), off(), NoShared, |machine| Lamp { machine });
                    out.spawn::<Lamp>(Slot(2), off(), NoShared, |machine| Lamp { machine });
                    out.spawn::<Dial>(Slot(1), off(), NoShared, |machine| Dial { machine });
                }
                Do::FlipPanel => out.send_to::<Panel>(Slot(1), flip(), Gone::Ignore("no panel")),
                Do::FlipLamp(id) => out.send_to::<Lamp>(Slot(id), flip(), Gone::Ignore("no lamp")),
                Do::EndHub => out.send_to::<Hub>(Slot(1), flip(), Gone::Ignore("no hub")),
            }
        }
    }

    fn started() -> Program<Room> {
        let mut program = Program::<Room>::new();
        let _ = program.send(&(), Do::Start);
        program
    }

    #[test]
    fn the_third_need_decides() {
        let mut program = started();
        let report = program.send(&(), Do::FlipLamp(1));
        assert!(report.removed::<Dial>().is_empty());
        let report = program.send(&(), Do::FlipLamp(2));
        assert_eq!(report.removed::<Dial>(), [Slot(1)]);
        assert!(program.audit(&()).is_ok());
    }

    #[test]
    fn the_second_need_decides() {
        let mut program = started();
        let report = program.send(&(), Do::FlipPanel);
        assert_eq!(report.removed::<Dial>(), [Slot(1)]);
        assert!(program.audit(&()).is_ok());
    }
}

/// The app lists what depends first, and no child looks at its parent's state: only the parent
/// being gone can end it. `Fruit` has its deciding needs second and third.
mod dependents_listed_first {
    use super::*;

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Root {
        machine: Locked<switch::Switch>,
    }
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Stem {
        machine: Locked<switch::Switch>,
    }
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Leaf {
        machine: Locked<switch::Switch>,
    }

    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Pot {
        machine: Locked<switch::Switch>,
    }
    #[derive(Clone, HoldsMachine)]
    #[machine(id = Slot)]
    pub struct Fruit {
        machine: Locked<switch::Switch>,
    }

    #[derive(Default, Clone, Wiring)]
    pub struct Plant {
        fruits: Machines<Fruit>,
        pots: Machines<Pot>,
        leaves: Machines<Leaf>,
        stems: Machines<Stem>,
        roots: Machines<Root>,
    }

    impl Wired<Plant> for Root {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            is_off(&self.machine)
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Plant, Self>, _: switch::Effect) {}
    }
    impl Wired<Plant> for Stem {
        type Needs = Unique<Root>;
        fn lives_while(&self, _: &Root) -> bool {
            true
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Plant, Self>, _: switch::Effect) {}
    }
    impl Wired<Plant> for Leaf {
        type Needs = SameId<Stem>;
        fn lives_while(&self, _: &Stem) -> bool {
            true
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Plant, Self>, _: switch::Effect) {}
    }

    impl Wired<Plant> for Pot {
        type Needs = Nothing;
        fn lives_while(&self, (): ()) -> bool {
            true
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, _: &mut Outbox<Plant, Self>, _: switch::Effect) {}
    }
    impl Wired<Plant> for Fruit {
        type Needs = (Every<Pot>, SameId<Leaf>, Unique<Pot>);
        fn lives_while(&self, _: (&Machines<Pot>, &Leaf, &Pot)) -> bool {
            true
        }
        type StartedBy = Outside;
        fn on_effect(&self, _: &Slot, out: &mut Outbox<Plant, Self>, _: switch::Effect) {
            // the second need counts as needed, so `send` builds
            out.send::<SameId<Leaf>>(flip());
            // the pot is needed as `Every` and `Unique`, not as `SameId`
            out.send_maybe::<SameId<Pot>>(flip(), Gone::Ignore("no pot with my id"));
        }
    }

    #[derive(Clone, Debug)]
    pub enum Do {
        Start,
        SecondPot,
        FlipFruit,
        EndRoot,
    }
    impl Door for Plant {
        type Facts = ();
        type Event = Do;
        type Out = ();
        fn door(out: &mut Outbox<Plant, Outside>, event: Do) {
            match event {
                Do::Start => {
                    out.spawn::<Root>(Slot(1), off(), NoShared, |machine| Root { machine });
                    out.spawn::<Stem>(Slot(1), off(), NoShared, |machine| Stem { machine });
                    out.spawn::<Leaf>(Slot(1), off(), NoShared, |machine| Leaf { machine });
                    out.spawn::<Pot>(Slot(1), off(), NoShared, |machine| Pot { machine });
                    out.spawn::<Fruit>(Slot(1), off(), NoShared, |machine| Fruit { machine });
                }
                Do::SecondPot => {
                    out.spawn::<Pot>(Slot(2), off(), NoShared, |machine| Pot { machine })
                }
                Do::FlipFruit => out.send_to::<Fruit>(Slot(1), flip(), Gone::Ignore("no fruit")),
                Do::EndRoot => out.send_to::<Root>(Slot(1), flip(), Gone::Ignore("no root")),
            }
        }
    }

    #[test]
    fn everything_below_a_machine_that_ends_goes_in_the_same_sweep() {
        let mut program = Program::<Plant>::new();
        let _ = program.send(&(), Do::Start);
        let report = program.send(&(), Do::EndRoot);
        assert_eq!(report.removed::<Root>(), [Slot(1)]);
        assert_eq!(report.removed::<Stem>(), [Slot(1)]);
        assert_eq!(report.removed::<Leaf>(), [Slot(1)]);
        assert_eq!(report.removed::<Fruit>(), [Slot(1)]);
        assert!(program.audit(&()).is_ok());
    }

    #[test]
    fn a_unique_that_is_the_third_need_keeps_a_second_one_out() {
        let mut program = Program::<Plant>::new();
        let _ = program.send(&(), Do::Start);
        let report = program.send(&(), Do::SecondPot);
        assert_eq!(
            report.refused::<Pot>(),
            [(Slot(2), Refused::Start(StartRefusal::OnlyOne))]
        );
    }

    #[test]
    fn a_need_in_second_place_can_be_sent_to() {
        let mut program = Program::<Plant>::new();
        let _ = program.send(&(), Do::Start);
        let report = program.send(&(), Do::FlipFruit);
        assert_eq!(report.moved::<Leaf>(), [Slot(1)]);
        assert_eq!(report.moved::<Pot>(), [Slot(1)]);
    }
}
