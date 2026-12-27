#!/usr/bin/env bash
# The checks a change has to pass: formatting, lints, tests.
set -euo pipefail

cd "$(dirname "$0")/.."

if command -v python3 >/dev/null 2>&1; then
  python=python3
elif command -v python >/dev/null 2>&1; then
  python=python
else
  echo "python3 is required to run scripts/check-boundaries.py" >&2
  exit 1
fi

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
"$python" scripts/check-boundaries.py

echo "ok"
