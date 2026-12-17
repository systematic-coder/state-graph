//! The crate and what its derives write build in a `#![no_std]` library, on the host and for a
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
fn a_no_std_library_with_machines_and_derives_builds_on_the_host() {
    check_fixture(&[]);
}

/// A missing target is a failure here, as in `scripts/check.sh`: nothing is installed for you.
#[test]
fn a_no_std_library_with_machines_and_derives_builds_for_a_target_with_no_std() {
    check_fixture(&["--target", "thumbv7em-none-eabihf"]);
}

/// A `std` path in the derive's source fails here at once, with its line, and not only in a
/// consumer's build.
#[test]
fn the_derive_source_names_no_std_path() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../state-graph-wiring-macros/src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&source).unwrap_or_else(|e| panic!("{e}")) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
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
    assert!(
        found.is_empty(),
        "derive source names std:\n{}",
        found.join("\n")
    );
}
