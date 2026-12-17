//! The picture file: one text that says what the types of the app say about its machines, so a
//! test can keep it in a committed file and a change shows in that file's diff. It reads only
//! types: no machine runs, and nothing is written here. A test hands the text to
//! `state_graph_diagram::assert_file_current`.
//!
//! Each concern states its own part (`Read::words` for the needs, `Starter::name`,
//! `Wired::MAY_OUTLIVE`, the sweep's `removal_order`); this file only joins them.
use crate::compute::ReadWord;
use crate::limits::{last_name, short_name};
use crate::private::{Starter, Store};
use crate::read::Read;
use crate::sweep::Plan;
use crate::{Door, HoldsMachine, Program, Wired, Wiring};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// What the types say about one machine type.
pub(crate) struct Described {
    name: &'static str,
    id: &'static str,
    started_by: &'static str,
    needs: Vec<(&'static str, &'static str)>,
    may_outlive: Option<&'static str>,
}

pub(crate) fn describe<A: Door + Store<T>, T: Wired<A>>() -> Described {
    let mut needs = Vec::new();
    <T::Needs as Read<A, T>>::words(&mut needs);
    Described {
        name: core::any::type_name::<T>(),
        id: short_name::<<T as HoldsMachine>::Id>(),
        started_by: <T::StartedBy as Starter<A>>::name(),
        needs,
        may_outlive: T::MAY_OUTLIVE,
    }
}

/// The picture of an app, built from its types.
pub struct Picture<A: Door> {
    plan: Plan<A>,
}

impl<A: Door + Wiring> Program<A> {
    /// The picture of this app: what each machine's `StartedBy`, `Needs` and `MAY_OUTLIVE` say,
    /// and the order the sweep removes machine types in. It needs no program and runs nothing.
    pub fn picture() -> Picture<A> {
        Picture {
            plan: A::__derive_only_plan(),
        }
    }
}

/// What the file says it does not show.
const NOT_SHOWN: &str = "not shown: whether a machine goes on living (`lives_while`), what is sent to whom, what a door function edits, and the bodies of functions.";

/// The same, for an app that has values.
const NOT_SHOWN_WITH_VALUES: &str = "not shown: whether a machine goes on living (`lives_while`), what is sent to whom, what a door function edits, what `compute` works out, and the bodies of functions.";

/// What a value reads, as written: machines by `show_machine`, values by the plan's names.
fn reads<A: Door>(
    words: &[ReadWord],
    plan: &Plan<A>,
    show_machine: &dyn Fn(&'static str) -> String,
) -> String {
    let parts: Vec<String> = words
        .iter()
        .map(|read| {
            let name = match read.word {
                "Computed" => String::from(plan.value_name(read.full)),
                _ => show_machine(read.full),
            };
            if read.maybe {
                format!("MayBeMissing<{}<{name}>>", read.word)
            } else {
                format!("{}<{name}>", read.word)
            }
        })
        .collect();
    match parts.as_slice() {
        [one] => one.clone(),
        many => format!("({})", many.join(", ")),
    }
}

impl<A: Door> Picture<A> {
    /// The values of each machine: the machine type and what they read.
    fn each_block(
        &self,
        each: &[(&'static str, &'static str, Vec<ReadWord>)],
        show_machine: &dyn Fn(&'static str) -> String,
    ) -> String {
        let width = each
            .iter()
            .map(|(name, _, _)| name.chars().count())
            .max()
            .unwrap_or(0);
        let of_width = each
            .iter()
            .map(|(_, of, _)| show_machine(of).chars().count())
            .max()
            .unwrap_or(0);
        let mut out = String::from("values of each machine\n");
        for (name, of, words) in each {
            out.push_str(&format!(
                "  {:<width$}   of {:<of_width$}   reads {}\n",
                name,
                show_machine(of),
                reads(words, &self.plan, show_machine)
            ));
        }
        out.push_str("  (worked out after the values above, for each machine that is there)\n\n");
        out
    }

    /// What each value reads, and the order they are worked out in.
    fn values_block(
        &self,
        values: &[(&'static str, Vec<ReadWord>)],
        show_machine: &dyn Fn(&'static str) -> String,
    ) -> String {
        let width = values
            .iter()
            .map(|(name, _)| name.chars().count())
            .max()
            .unwrap_or(0);
        let mut out = String::from("values\n");
        for (name, words) in values {
            out.push_str(&format!(
                "  {:<width$}   reads {}\n",
                name,
                reads(words, &self.plan, show_machine)
            ));
        }
        let order: Vec<&str> = self
            .plan
            .value_order()
            .iter()
            .map(|&at| values[at].0)
            .collect();
        out.push_str(&format!(
            "  worked out in this order: {}\n  (a value comes after the values it reads; once at the end of a call that changed a machine)\n\n",
            order.join(", ")
        ));
        out
    }

    /// The text. The same app gives the same text on every run.
    pub fn text(&self) -> String {
        let machines: Vec<Described> = self.plan.describe_all();
        let names: Vec<&'static str> = machines.iter().map(|each| each.name).collect();
        // A name is short when no other machine type has the same short name.
        let show = |full: &'static str| -> String {
            let short = last_name(full);
            let same = names
                .iter()
                .filter(|other| last_name(other) == short)
                .count();
            if same > 1 && names.contains(&full) {
                String::from(full)
            } else {
                String::from(short)
            }
        };
        let rows: Vec<[String; 4]> = machines
            .iter()
            .map(|each| {
                let needs = match each.needs.as_slice() {
                    [] => String::from("Nothing"),
                    [one] => format!("{}<{}>", one.0, show(one.1)),
                    many => {
                        let parts: Vec<String> = many
                            .iter()
                            .map(|(word, full)| format!("{word}<{}>", show(full)))
                            .collect();
                        format!("({})", parts.join(", "))
                    }
                };
                [
                    show(each.name),
                    format!("id {}", each.id),
                    format!("started by {}", show(each.started_by)),
                    format!("needs {needs}"),
                ]
            })
            .collect();
        let widths: [usize; 3] = core::array::from_fn(|column| {
            rows.iter()
                .map(|row| row[column].chars().count())
                .max()
                .unwrap_or(0)
        });
        let mut out = format!(
            "wiring of {}   (written by a test; commit it and read its diff)\n\nmachines\n",
            short_name::<A>()
        );
        for (row, each) in rows.iter().zip(&machines) {
            let mut line = String::from("  ");
            for (column, width) in widths.iter().enumerate() {
                line.push_str(&format!("{:<width$}   ", row[column]));
            }
            line.push_str(&row[3]);
            if let Some(why) = each.may_outlive {
                line.push_str(&format!("   may outlive: {why:?}"));
            }
            out.push_str(&line);
            out.push('\n');
        }
        let order: Vec<String> = self
            .plan
            .removal_order()
            .into_iter()
            .map(|at| show(machines[at].name))
            .collect();
        out.push_str(&format!(
            "  removed in this order: {}\n  (what needs another goes first; within a type, the higher id first)\n\n",
            order.join(", ")
        ));
        let values = self.plan.describe_values();
        if !values.is_empty() {
            out.push_str(&self.values_block(&values, &show));
        }
        let each = self.plan.describe_each();
        if !each.is_empty() {
            out.push_str(&self.each_block(&each, &show));
        }
        out.push_str(if values.is_empty() && each.is_empty() {
            NOT_SHOWN
        } else {
            NOT_SHOWN_WITH_VALUES
        });
        out.push('\n');
        out
    }
}
