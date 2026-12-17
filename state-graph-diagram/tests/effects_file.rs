//! The effects file: rendering, the unreached rule, and the two `no_effects` checks.

#![allow(clippy::expect_used)]

use state_graph::machine;
use state_graph_diagram::{EffectsFile, Samples};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Count {
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShutAnnounced;
#[derive(Clone, Debug, PartialEq)]
pub struct OpenAnnounced;

mod gate {
    use super::*;

    machine! {
        name: Gate;
        refusals: "t.gate";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Close, Reopen, Note, Lock }
        shared: Count;
        reactions {
            announce_shut -> ShutAnnounced;
            announce_open -> OpenAnnounced;
        }

        start: Open;
        final: [];

        transitions {
            Open + Close => Shut;
            Shut + Reopen => Open;
            Open + Reopen => unchanged("already open");
            Shut + Close => unchanged("already shut");
            [Open, Shut] + Note => same by bump no_effects("a note only bumps the counter");
            Open + Lock => refused(not_shut);
            Shut + Lock => Shut | Open by try_lock;
        }
    }

    fn bump(_i: &Note, count: &mut Count) -> Result<(), BumpRefusal> {
        count.n += 1;
        Ok(())
    }

    fn try_lock(_s: &Shut, _i: &Lock, count: &mut Count) -> Result<ShutLock, ShutLockRefusal> {
        count.n += 1;
        Ok(if count.n >= 2 {
            ShutLock::Open(Open)
        } else {
            ShutLock::Shut(Shut)
        })
    }

    fn announce_shut(c: &Change<'_>) -> Vec<ShutAnnounced> {
        match (c.old, c.new) {
            (State::Open(_), State::Shut(_)) => vec![ShutAnnounced],
            _ => vec![],
        }
    }

    fn announce_open(c: &Change<'_>) -> Vec<OpenAnnounced> {
        match (c.old, c.new) {
            (State::Shut(_), State::Open(_)) => vec![OpenAnnounced],
            _ => vec![],
        }
    }

    pub fn full() -> Samples<Gate> {
        Samples::new()
            .state("open_zero", State::Open(Open), Count { n: 0 })
            .state("shut_zero", State::Shut(Shut), Count { n: 0 })
            .state("shut_one", State::Shut(Shut), Count { n: 1 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("reopen", Input::Reopen(Reopen), state_graph::NoGiven)
            .input("note", Input::Note(Note), state_graph::NoGiven)
            .input("lock", Input::Lock(Lock), state_graph::NoGiven)
    }

    pub fn without_lock() -> Samples<Gate> {
        Samples::new()
            .state("open_zero", State::Open(Open), Count { n: 0 })
            .state("shut_zero", State::Shut(Shut), Count { n: 0 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("reopen", Input::Reopen(Reopen), state_graph::NoGiven)
            .input("note", Input::Note(Note), state_graph::NoGiven)
            .input("lock", Input::Lock(Lock), state_graph::NoGiven)
    }

    /// Only an open gate gets `lock`: that sample is refused, which reaches nothing.
    pub fn refused_lock_only() -> Samples<Gate> {
        Samples::new()
            .state("open_zero", State::Open(Open), Count { n: 0 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("lock", Input::Lock(Lock), state_graph::NoGiven)
    }
}

#[test]
fn the_file_lists_what_each_row_and_target_produced() {
    EffectsFile::new(gate::full()).assert_current("tests/gate.effects.txt");
}

#[test]
#[should_panic(
    expected = "row `Shut + Lock` -> `Open` was not moved by any sample: add a sample state or input, or delete the row"
)]
fn a_target_no_sample_moved_fails() {
    EffectsFile::new(gate::without_lock()).assert_current("tests/not_written.effects.txt");
}

#[test]
#[should_panic(expected = "row `Shut + Lock` -> `Shut` was not moved by any sample")]
fn a_refused_sample_reaches_nothing() {
    EffectsFile::new(gate::refused_lock_only()).assert_current("tests/not_written.effects.txt");
}

mod marked_wrong {
    use super::*;

    machine! {
        name: Wrong;
        refusals: "t.wrong";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Close, Note }
        shared: Count;
        reactions { announce -> ShutAnnounced; }

        start: Open;
        final: [];

        transitions {
            Open + Close => Shut;
            Shut + Close => Open;
            [Open, Shut] + Note => same by bump no_effects("a note only bumps the counter");
        }
    }

    fn bump(_i: &Note, count: &mut Count) -> Result<(), BumpRefusal> {
        count.n += 1;
        Ok(())
    }

    /// Fires on every move, the marked row included.
    fn announce(_c: &Change<'_>) -> Vec<ShutAnnounced> {
        vec![ShutAnnounced]
    }

    #[test]
    #[should_panic(
        expected = "row `Open + Note` is marked no_effects(\"a note only bumps the counter\") but sample state `counting_two` produced ShutAnnounced: delete the mark or change the reaction"
    )]
    fn a_marked_row_that_caused_an_effect_fails() {
        let samples = Samples::<Wrong>::new()
            .state("counting_two", State::Open(Open), Count { n: 2 })
            .state("shut", State::Shut(Shut), Count { n: 0 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("note", Input::Note(Note), state_graph::NoGiven);
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }

    #[test]
    #[should_panic(expected = "row `Shut + Note` -> `Shut` was not moved by any sample")]
    fn a_marked_row_no_sample_reaches_fails() {
        let samples = Samples::<Wrong>::new()
            .state("open", State::Open(Open), Count { n: 0 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("note", Input::Note(Note), state_graph::NoGiven);
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }
}

mod unmarked {
    use super::*;

    machine! {
        name: Plain;
        refusals: "t.plain";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Close, Note }
        shared: Count;
        reactions { announce -> ShutAnnounced; }

        start: Open;
        final: [];

        transitions {
            Open + Close => Shut;
            Shut + Close => Open;
            [Open, Shut] + Note => same by bump;
        }
    }

    fn bump(_i: &Note, count: &mut Count) -> Result<(), BumpRefusal> {
        count.n += 1;
        Ok(())
    }

    fn announce(c: &Change<'_>) -> Vec<ShutAnnounced> {
        if c.old == c.new {
            vec![]
        } else {
            vec![ShutAnnounced]
        }
    }

    #[test]
    #[should_panic(
        expected = "row `Shut + Note` moved in every sample and caused nothing: add the missing reaction, or mark the row no_effects(\"reason\")"
    )]
    fn an_unmarked_moving_row_that_caused_nothing_fails() {
        let samples = Samples::<Plain>::new()
            .state("open", State::Open(Open), Count { n: 0 })
            .state("shut", State::Shut(Shut), Count { n: 0 })
            .input("close", Input::Close(Close), state_graph::NoGiven)
            .input("note", Input::Note(Note), state_graph::NoGiven);
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }
}

mod decided {
    use super::*;

    machine! {
        name: Page;
        refusals: "t.page";
        derive: Debug, Clone, PartialEq;

        states { Showing, Gone }
        inputs { Refresh, Close }
        shared: Count;
        reactions { render -> ShutAnnounced; }

        start: Showing;
        final: [Gone];

        transitions {
            Showing + Refresh => Showing | unchanged by update;
            Showing + Close => Gone;
            Gone + Refresh => refused(gone) | unchanged by late;
            Gone + Close => unchanged("already closed");
        }
    }

    /// Unchanged when the counter is even; otherwise a move to the same state.
    fn update(
        _s: &Showing,
        _i: &Refresh,
        count: &mut Count,
    ) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
        if count.n.is_multiple_of(2) {
            Ok(ShowingRefresh::Unchanged)
        } else {
            Ok(ShowingRefresh::Showing(Showing))
        }
    }

    /// Bumps shared data and still answers unchanged: wrong.
    fn late(_s: &Gone, _i: &Refresh, count: &mut Count) -> Result<GoneRefresh, GoneRefreshRefusal> {
        count.n += 1;
        Ok(GoneRefresh::Unchanged)
    }

    fn render(c: &Change<'_>) -> Vec<ShutAnnounced> {
        if c.old == c.new && c.old_shared.n != 0 {
            vec![ShutAnnounced]
        } else {
            vec![]
        }
    }

    fn samples(showing: &[(&str, u32)]) -> Samples<Page> {
        let mut samples = Samples::<Page>::new();
        for (name, n) in showing {
            samples = samples.state(name, State::Showing(Showing), Count { n: *n });
        }
        samples
            .input("refresh", Input::Refresh(Refresh), state_graph::NoGiven)
            .input("close", Input::Close(Close), state_graph::NoGiven)
    }

    #[test]
    #[should_panic(
        expected = "row `Showing + Refresh` can answer unchanged but no sample reached that answer: add a sample or delete `| unchanged`"
    )]
    fn a_decided_row_no_sample_answers_unchanged_fails() {
        EffectsFile::new(samples(&[("showing_1", 1)]))
            .assert_current("tests/not_written.effects.txt");
    }

    #[test]
    #[should_panic(
        expected = "row `Gone + Refresh` answered unchanged for sample `gone_0 + refresh` but its function changed shared data: change shared data only when answering with the state"
    )]
    fn an_unchanged_answer_that_changed_shared_data_fails() {
        let samples =
            samples(&[("showing_0", 0)]).state("gone_0", State::Gone(Gone), Count { n: 0 });
        EffectsFile::new(samples).assert_current("tests/not_written.effects.txt");
    }
}

mod decided_lines {
    use super::*;

    machine! {
        name: Page;
        refusals: "t.page_lines";
        derive: Debug, Clone, PartialEq;

        states { Showing, Gone }
        inputs { Refresh, Close }
        shared: Count;
        reactions { render -> ShutAnnounced; }

        start: Showing;
        final: [Gone];

        transitions {
            Showing + Refresh => Showing | unchanged by update;
            Showing + Close => Gone;
            Gone + Refresh => refused(gone) | unchanged by late;
            Gone + Close => unchanged("already closed");
        }
    }

    fn update(
        _s: &Showing,
        _i: &Refresh,
        count: &mut Count,
    ) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
        if count.n.is_multiple_of(2) {
            Ok(ShowingRefresh::Unchanged)
        } else {
            Ok(ShowingRefresh::Showing(Showing))
        }
    }

    fn late(
        _s: &Gone,
        _i: &Refresh,
        _count: &mut Count,
    ) -> Result<GoneRefresh, GoneRefreshRefusal> {
        Ok(GoneRefresh::Unchanged)
    }

    /// Fires when the counter is odd, so a refresh that came out unchanged (even) is quiet.
    fn render(c: &Change<'_>) -> Vec<ShutAnnounced> {
        if c.old_shared.n.is_multiple_of(2) {
            vec![]
        } else {
            vec![ShutAnnounced]
        }
    }

    /// A row that can answer unchanged lists the samples that did, and a row with no
    /// target but an unchanged answer is never printed as "refused only".
    #[test]
    fn the_unchanged_answers_are_listed() {
        let samples = Samples::<Page>::new()
            .state("showing_0", State::Showing(Showing), Count { n: 0 })
            .state("showing_1", State::Showing(Showing), Count { n: 1 })
            .state("gone", State::Gone(Gone), Count { n: 0 })
            .input("refresh", Input::Refresh(Refresh), state_graph::NoGiven)
            .input("close", Input::Close(Close), state_graph::NoGiven);
        EffectsFile::new(samples).assert_current("tests/page.effects.txt");
    }
}

mod stale_file {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sg-effects-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("gate.effects.txt")
    }

    fn panic_text(path: &std::path::Path) -> String {
        let failure = catch_unwind(AssertUnwindSafe(|| {
            EffectsFile::new(gate::full()).assert_current(path);
        }))
        .expect_err("a stale file must fail the test");
        failure
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn a_file_with_the_wrong_text_fails_and_is_rewritten() {
        let path = temp("wrong");
        std::fs::write(&path, "not the effects\n").expect("write");
        let message = panic_text(&path);
        assert!(
            message.contains("was stale and has been rewritten; commit it"),
            "{message}"
        );
        let right = std::fs::read_to_string("tests/gate.effects.txt").expect("fixture");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), right);
    }

    #[test]
    fn a_missing_file_fails_and_is_written() {
        let path = temp("missing");
        let _ = std::fs::remove_file(&path);
        let message = panic_text(&path);
        assert!(
            message.contains("was stale and has been rewritten; commit it"),
            "{message}"
        );
        let right = std::fs::read_to_string("tests/gate.effects.txt").expect("fixture");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), right);
    }
}
