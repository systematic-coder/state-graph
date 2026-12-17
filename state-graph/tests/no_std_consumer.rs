//! `machine!` output builds in a `#![no_std]` crate except for the `coded-error` derive's
//! own `std` paths. Delete the first test when `coded-error` stops using them.

use std::path::Path;
use std::process::Command;

/// The derive reports the same error twice; the short format prints it once.
const REMAINING_ERRORS: &[&str] = &["src/lib.rs:14:1: error[E0433]: cannot find `std` in the list of imported crates: could not find `std` in the list of imported crates"];

#[test]
fn a_no_std_library_fails_only_in_the_coded_error_derive() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no_std_consumer");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no_std_consumer");
    let output = Command::new(env!("CARGO"))
        .args([
            "check",
            "--locked",
            "--message-format",
            "short",
            "--color",
            "never",
        ])
        .arg("--manifest-path")
        .arg(fixture.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .output()
        .unwrap_or_else(|error| panic!("cannot run cargo: {error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let errors: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains(": error"))
        .collect();
    assert_eq!(errors, REMAINING_ERRORS, "full output:\n{stderr}");
    assert!(!output.status.success());
}

/// Nothing the macro writes may name `std`: a string search over its expansion code
/// catches a `::std` path that a no_std build would only reject much later.
#[test]
fn the_macro_source_names_no_std_path() {
    let expand = Path::new(env!("CARGO_MANIFEST_DIR")).join("../state-graph-macros/src");
    let mut files = vec![expand.join("expand.rs")];
    for entry in std::fs::read_dir(expand.join("expand")).unwrap_or_else(|e| panic!("{e}")) {
        files.push(entry.unwrap_or_else(|e| panic!("{e}")).path());
    }
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if code.contains("::std") || code.contains("\"std") {
                found.push(format!(
                    "{}:{}: {}",
                    file.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "generated code names std:\n{}",
        found.join("\n")
    );
}
