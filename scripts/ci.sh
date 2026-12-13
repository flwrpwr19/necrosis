#!/bin/sh
# Necrosis workspace CI gate: format check, lint, tests.
# Exits nonzero on the first failing step.
set -e

python3 -B -m unittest discover -s scripts/tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
