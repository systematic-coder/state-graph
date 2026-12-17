//! An app with 40 machine types still builds in reasonable time: the work of the derive grows
//! with the pairs of types, and a table that compared names took minutes.
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

fn cargo_check(fixture: &Path, target: &Path, only: &[&str]) -> Result<(), String> {
    let output = Command::new(env!("CARGO"))
        .args(["check", "--locked", "--color", "never"])
        .args(only)
        .arg("--manifest-path")
        .arg(fixture.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", target)
        .output()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

#[test]
fn forty_machine_types_build_in_reasonable_time() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/many_types");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("many_types");
    // the libraries first, so the clock measures only the app with its 40 types
    if let Err(stderr) = cargo_check(&fixture, &target, &["-p", "state-graph-wiring"]) {
        panic!("{stderr}");
    }
    let started = Instant::now();
    if let Err(stderr) = cargo_check(&fixture, &target, &[]) {
        panic!("{stderr}");
    }
    let took = started.elapsed();
    assert!(
        took < Duration::from_secs(60),
        "the check of 40 machine types took {took:?}"
    );
}
