#!/usr/bin/env bash
# The checks a change has to pass: formatting, lints, tests.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 scripts/check-boundaries.py

echo "ok"
