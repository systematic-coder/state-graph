#!/usr/bin/env bash
# Every cargo call goes through cargo-slot (max 2 heavy compiles machine-wide).
set -euo pipefail
cd "$(dirname "$0")/.."
SLOT="${CARGO_SLOT:-$(command -v cargo-slot || true)}"
[ -x "$SLOT" ] || SLOT=""   # CI and other machines run cargo directly

$SLOT cargo fmt --all -- --check
$SLOT cargo clippy --workspace --all-targets -- -D warnings
$SLOT cargo test --workspace

# no_std: the core must build for a target with no std. A missing target is a failure,
# not a skip: this script installs nothing, so install it first. NO_STD_TARGET exists
# so the failure path can be tried with a target name that is not installed.
TARGET="${NO_STD_TARGET:-thumbv7em-none-eabihf}"
if ! command -v rustup >/dev/null || ! rustup target list --installed | grep -qx "$TARGET"; then
    echo "no_std target $TARGET is not installed: run 'rustup target add $TARGET' (this script installs nothing), then run it again" >&2
    exit 1
fi
$SLOT cargo check -p state-graph --target "$TARGET"
$SLOT cargo check -p state-graph-wiring --target "$TARGET"

# state-graph never depends on the wiring crates. The tree is read into a variable first, so a
# failing `cargo tree` stops the script instead of passing an empty search.
tree="$($SLOT cargo tree -p state-graph --prefix none --format '{lib}')"
if grep -q state_graph_wiring <<<"$tree"; then
    echo "state-graph depends on a wiring crate: the dependency runs the other way only" >&2
    exit 1
fi
