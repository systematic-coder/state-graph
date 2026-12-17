//! A reaction that must look at what changed (state or shared data), and one effect
//! returned twice in one step.

use state_graph::{machine, NoGiven, NoShared};
use state_graph_diagram::{EffectsFile, Samples};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Changed;

#[derive(Clone, Debug, PartialEq)]
pub struct Tick;

/// Shared data without `except`: `new_shared` is `&Count`.
mod plain {
    use super::*;

    machine! {
        name: Ledger;
        refusals: "t.ledger";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Note, Close, Hum }
        shared: Count;
        reactions { changed -> Changed; }

        start: Open;
        final: [];

        transitions {
            [Open, Shut] + Note => same | refused(full) by bump;
            Open + Close => Shut;
            Shut + Close => Open;
            [Open, Shut] + Hum => unchanged("a hum changes nothing");
        }
    }

    fn bump(_i: &Note, count: &mut Count) -> Result<(), BumpRefusal> {
        count.n += 1;
        Ok(())
    }

    fn changed(c: &Change<'_>) -> Vec<Changed> {
        if c.old != c.new || c.old_shared != c.new_shared {
            vec![Changed]
        } else {
            vec![]
        }
    }

    #[test]
    fn a_move_that_changes_only_shared_data_shows_its_effect() {
        let samples = Samples::<Ledger>::new()
            .state("open", State::Open(Open), Count { n: 0 })
            .state("shut", State::Shut(Shut), Count { n: 0 })
            .input("note", Input::Note(Note), NoGiven)
            .input("close", Input::Close(Close), NoGiven)
            .input("hum", Input::Hum(Hum), NoGiven);
        EffectsFile::new(samples).assert_current("tests/changed_plain.effects.txt");
    }
}

/// Shared data with an `except` state: `new_shared` is `Option<&Count>`.
mod except {
    use super::*;

    machine! {
        name: Ledger;
        refusals: "t.ledger_except";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut, Gone }
        inputs { Note, Close, Hum }
        shared: Count except [Gone];
        reactions { changed -> Changed; }

        start: Open;
        final: [Gone];

        transitions {
            [Open, Shut] + Note => same | refused(full) by bump;
            Open + Close => Shut;
            Shut + Close => Gone;
            [Open, Shut] + Hum => unchanged("a hum changes nothing");
            Gone + [Note, Close, Hum] => refused(gone);
        }
    }

    fn bump(_i: &Note, count: &mut Count) -> Result<(), BumpRefusal> {
        count.n += 1;
        Ok(())
    }

    fn changed(c: &Change<'_>) -> Vec<Changed> {
        if c.old != c.new || Some(c.old_shared) != c.new_shared {
            vec![Changed]
        } else {
            vec![]
        }
    }

    #[test]
    fn the_check_compiles_with_except_states_and_shows_the_effect() {
        let samples = Samples::<Ledger>::new()
            .state("open", State::Open(Open), Count { n: 0 })
            .state("shut", State::Shut(Shut), Count { n: 0 })
            .input("note", Input::Note(Note), NoGiven)
            .input("close", Input::Close(Close), NoGiven)
            .input("hum", Input::Hum(Hum), NoGiven);
        EffectsFile::new(samples).assert_current("tests/changed_except.effects.txt");
    }
}

/// One reaction returns the same effect twice: the file shows it once.
mod twice {
    use super::*;

    machine! {
        name: Pair;
        refusals: "t.pair";
        derive: Debug, Clone, PartialEq;

        states { A, B }
        inputs { Go }
        reactions { tick_twice -> Tick; }

        start: A;
        final: [];

        transitions {
            A + Go => B;
            B + Go => A;
        }
    }

    fn tick_twice(_c: &Change<'_>) -> Vec<Tick> {
        vec![Tick, Tick]
    }

    #[test]
    fn the_same_effect_twice_in_one_step_is_shown_once() {
        let samples = Samples::<Pair>::new()
            .state("a", State::A(A), NoShared)
            .state("b", State::B(B), NoShared)
            .input("go", Input::Go(Go), NoGiven);
        EffectsFile::new(samples).assert_current("tests/twice.effects.txt");
    }
}
