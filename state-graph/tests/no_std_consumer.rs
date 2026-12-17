//! `machine!` output builds in a `#![no_std]` crate that has `alloc`: on the host, and for a
//! target with no `std` at all.

use std::path::Path;
use std::process::Command;

fn check_fixture(extra: &[&str]) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no_std_consumer");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no_std_consumer");
    let output = Command::new(env!("CARGO"))
        .args(["check", "--locked", "--color", "never"])
        .args(extra)
        .arg("--manifest-path")
        .arg(fixture.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .output()
        .unwrap_or_else(|error| panic!("cannot run cargo: {error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
}

#[test]
fn a_no_std_library_builds_on_the_host() {
    check_fixture(&[]);
}

/// A missing target is a failure here, as in `scripts/check.sh`: nothing is installed for you.
#[test]
fn a_no_std_library_builds_for_a_target_with_no_std() {
    check_fixture(&["--target", "thumbv7em-none-eabihf"]);
}

/// A `std` path in the macro's source fails here at once, with its line, and not only in a
/// consumer's build. The macro's own `use std::` runs at build time and is fine.
#[test]
fn the_macro_source_names_no_std_path() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../state-graph-macros/src");
    let mut found = Vec::new();
    let mut dirs = vec![source];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            for (number, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                if code.trim_start().starts_with("use std::") {
                    continue;
                }
                let names_std = code.match_indices("std::").any(|(at, _)| {
                    !code[..at]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_')
                });
                if names_std || code.contains("\"std") {
                    found.push(format!(
                        "{}:{}: {}",
                        path.display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "macro source names std:\n{}",
        found.join("\n")
    );
}
