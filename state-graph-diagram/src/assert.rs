use crate::to_diag_json;
use state_graph::Machine;
use std::path::Path;

/// Writes the current diagram to `path`; panics if the file was missing or differed.
///
/// `path` is relative to the test's working directory, which cargo sets to the crate dir.
pub fn assert_diagram_current<M: Machine>(path: impl AsRef<Path>) {
    let path = path.as_ref();
    let expected = to_diag_json(M::GRAPH);
    if std::fs::read_to_string(path).ok().as_deref() == Some(expected.as_str()) {
        return;
    }
    if let Err(error) = std::fs::write(path, &expected) {
        panic!("could not rewrite diagram {}: {error}", path.display());
    }
    panic!(
        "diagram {} was stale and has been rewritten; commit it",
        path.display()
    );
}
