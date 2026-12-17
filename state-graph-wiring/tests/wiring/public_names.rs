//! The names `lib.rs` exports and the README's table of them are the same list.
use std::collections::BTreeSet;

/// The names a person can write after `state_graph_wiring::`. Everything public in `lib.rs` has to
/// be a `pub use`, a `pub mod` or the hidden `__private`; anything else fails here.
fn exported() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let source = include_str!("../../src/lib.rs");
    let before_hidden = match source.split_once("pub mod __private {") {
        Some((before, _)) => before,
        None => panic!("lib.rs has no `__private`: read its public names another way"),
    };
    for statement in before_hidden.split(';') {
        let Some(at) = statement.find("pub ") else {
            continue;
        };
        let statement = &statement[at..];
        if let Some(name) = statement.strip_prefix("pub mod ") {
            names.insert(name.trim().to_string());
        } else if let Some(path) = statement.strip_prefix("pub use ") {
            let last = path.rsplit("::").next().unwrap_or(path);
            for name in last.trim_matches(['{', '}']).split(',') {
                if !name.trim().is_empty() {
                    names.insert(name.trim().to_string());
                }
            }
        } else {
            panic!("lib.rs exports something this test cannot read: {statement}");
        }
    }
    names
}

/// The first column of the table under "All public names".
fn in_the_readme() -> Vec<String> {
    let readme = include_str!("../../README.md");
    let Some((_, after)) = readme.split_once("\n## All public names\n") else {
        panic!("the README has no part `All public names`");
    };
    let part = after.split("\n## ").next().unwrap_or(after);
    part.lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|line| line.split_once('`'))
        .map(|(name, _)| name.to_string())
        .collect()
}

#[test]
fn the_readme_lists_every_public_name_once_and_no_other() {
    let listed = in_the_readme();
    let once: BTreeSet<String> = listed.iter().cloned().collect();
    assert_eq!(listed.len(), once.len(), "a name stands twice in the table");
    assert_eq!(
        once,
        exported(),
        "left: the README's table; right: what lib.rs exports"
    );
}
