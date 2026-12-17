//! One line per row and target lists each different combination of effects a single step
//! produced, separated by ` | `.

#![allow(clippy::expect_used)]

use state_graph::{machine, NoGiven};
use state_graph_diagram::{EffectsFile, Samples};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record;
#[derive(Clone, Debug, PartialEq)]
pub struct After;
#[derive(Clone, Debug, PartialEq)]
pub struct Complete;

macro_rules! desk {
    ($module:ident, $namespace:literal, $record:item, $after:item, $complete:item) => {
        mod $module {
            use super::*;

            machine! {
                name: Desk;
                refusals: $namespace;
                derive: Debug, Clone, PartialEq;

                states { Idle, Done }
                inputs { Finish }
                shared: Count;
                reactions {
                    record -> Record;
                    after -> After;
                    complete -> Complete;
                }

                start: Idle;
                final: [Done];

                transitions {
                    Idle + Finish => Done;
                    Done + Finish => refused(done);
                }
            }

            $record
            $after
            $complete

            pub fn samples(counts: &[u32]) -> Samples<Desk> {
                let mut samples = Samples::<Desk>::new();
                for n in counts {
                    samples = samples.state(&format!("idle_{n}"), State::Idle(Idle), Count { n: *n });
                }
                samples.input("finish", Input::Finish(Finish), NoGiven)
            }
        }
    };
}

// Record always; After at one, Complete at two: two alternatives that never happen together.
desk!(
    apart,
    "t.apart",
    fn record(_c: &Change<'_>) -> Vec<Record> {
        vec![Record]
    },
    fn after(c: &Change<'_>) -> Vec<After> {
        if c.old_shared.n == 1 {
            vec![After]
        } else {
            vec![]
        }
    },
    fn complete(c: &Change<'_>) -> Vec<Complete> {
        if c.old_shared.n == 2 {
            vec![Complete]
        } else {
            vec![]
        }
    }
);

// The same machine after a reaction change: Complete now also fires at one.
desk!(
    together,
    "t.together",
    fn record(_c: &Change<'_>) -> Vec<Record> {
        vec![Record]
    },
    fn after(c: &Change<'_>) -> Vec<After> {
        if c.old_shared.n == 1 {
            vec![After]
        } else {
            vec![]
        }
    },
    fn complete(c: &Change<'_>) -> Vec<Complete> {
        if c.old_shared.n == 1 || c.old_shared.n == 2 {
            vec![Complete]
        } else {
            vec![]
        }
    }
);

// Record only when something is open.
desk!(
    sometimes,
    "t.sometimes",
    fn record(c: &Change<'_>) -> Vec<Record> {
        if c.old_shared.n > 0 {
            vec![Record]
        } else {
            vec![]
        }
    },
    fn after(_c: &Change<'_>) -> Vec<After> {
        vec![]
    },
    fn complete(_c: &Change<'_>) -> Vec<Complete> {
        vec![]
    }
);

#[test]
fn two_samples_with_different_combinations_give_both() {
    EffectsFile::new(apart::samples(&[1, 2])).assert_current("tests/combo.effects.txt");
}

#[test]
fn the_sample_order_does_not_change_the_file() {
    EffectsFile::new(apart::samples(&[2, 1])).assert_current("tests/combo.effects.txt");
}

#[test]
fn the_same_combination_from_several_samples_appears_once() {
    EffectsFile::new(apart::samples(&[2, 1, 2, 1])).assert_current("tests/combo.effects.txt");
}

#[test]
fn an_empty_and_a_non_empty_combination_show_the_empty_one_first() {
    EffectsFile::new(sometimes::samples(&[1, 0])).assert_current("tests/combo_empty.effects.txt");
}

#[test]
fn a_reaction_change_that_makes_alternatives_happen_together_makes_the_file_stale() {
    let dir = std::env::temp_dir().join(format!("sg-combo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("combo.effects.txt");
    std::fs::copy("tests/combo.effects.txt", &path).expect("copy the committed file");
    let failure = catch_unwind(AssertUnwindSafe(|| {
        EffectsFile::new(together::samples(&[1, 2])).assert_current(&path);
    }))
    .expect_err("the changed reaction must make the file stale");
    let message = failure
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(
        message.contains("was stale and has been rewritten"),
        "{message}"
    );
    let now = std::fs::read_to_string(&path).expect("read");
    assert!(
        now.contains("-> Done: Record, After, Complete | Record, Complete"),
        "{now}"
    );
}
