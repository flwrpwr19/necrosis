#!/bin/sh
# Necrosis workspace CI gate: format check, lint, tests.
# Exits nonzero on the first failing step.
set -e

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
