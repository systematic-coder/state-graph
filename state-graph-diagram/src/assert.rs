use crate::to_diag_json;
use state_graph::Machine;
use std::path::Path;

/// Writes the current diagram to `path`; panics if the file was missing or differed.
///
/// `path` is relative to the test's working directory, which cargo sets to the crate dir.
pub fn assert_diagram_current<M: Machine>(path: impl AsRef<Path>) {
    assert_file_current(path, &to_diag_json(M::GRAPH));
}

/// Compares the file at `path` with `text`. A missing or different file is rewritten with
/// `text` and the test fails once, so the change shows in the diff; the next run passes.
/// The diagram, the effects file and the wiring picture all compare through this function.
///
/// `path` is relative to the test's working directory, which cargo sets to the crate dir.
pub fn assert_file_current(path: impl AsRef<Path>, text: &str) {
    let path = path.as_ref();
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return;
    }
    if let Err(error) = std::fs::write(path, text) {
        panic!("could not rewrite {}: {error}", path.display());
    }
    panic!(
        "{} was stale and has been rewritten; commit it",
        path.display()
    );
}
