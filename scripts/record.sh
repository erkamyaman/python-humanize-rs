#!/usr/bin/env bash
# Records humanize again: its own test suite (pytest, through the adapter) plus the generated
# inputs (scripts/gen-inputs.py), with messages compared and the clock pinned.
# Usage: scripts/record.sh [folder]
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
dest="${1:-$here/target/original/humanize}"
"$here/scripts/setup-original.sh" "$dest"
cd "$dest"
export PATH="$dest/.venv/bin:$PATH" TZ=UTC
python3 "$here/scripts/gen-inputs.py" > rust/humanize/inputs.jsonl
rust-anything record rust/humanize --count 0 --messages --pin-clock \
  --inputs rust/humanize/inputs.jsonl --from-tests -- \
  python3 -m pytest -q -p no:cacheprovider tests --ignore tests/test_benchmarks.py
gzip -9 -c rust/humanize/cases.jsonl > "$here/cases/cases.jsonl.gz"
gzip -9 -c rust/humanize/inputs.jsonl > "$here/cases/inputs.jsonl.gz"
echo "cases written to $here/cases/cases.jsonl.gz"
