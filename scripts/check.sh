#!/usr/bin/env bash
# Every cargo call goes through cargo-slot (max 2 heavy compiles machine-wide).
set -euo pipefail
cd "$(dirname "$0")/.."
SLOT="${CARGO_SLOT:-$(command -v cargo-slot || true)}"
[ -x "$SLOT" ] || SLOT=""   # CI and other machines run cargo directly

$SLOT cargo fmt --all -- --check
$SLOT cargo clippy --workspace --all-targets -- -D warnings
$SLOT cargo test --workspace

# no_std: the core must build for a target with no std. Skipped when the target is absent.
if rustup target list --installed | grep -q thumbv7em-none-eabihf; then
    $SLOT cargo check -p state-graph --target thumbv7em-none-eabihf
else
    echo "no_std target not installed, skipped"
fi
