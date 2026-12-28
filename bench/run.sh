#!/usr/bin/env bash
# Times python-humanize-rs against humanize on the same recorded inputs. Both sides check every
# answer against the recorded one first. Runs each side 5 times, taking turns, and keeps the best.
# Needs Python 3.11+ and a Rust toolchain.
# Usage: bench/run.sh [folder]   (the humanize folder setup-original.sh made)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/.."
orig="${1:-$root/target/original/humanize}"
out="$here/out"
[ -x "$orig/.venv/bin/python3" ] || "$root/scripts/setup-original.sh" "$orig"
py="$orig/.venv/bin/python3"
export TZ=UTC PYTHONDONTWRITEBYTECODE=1
mkdir -p "$out"
rm -f "$out"/*.json
"$py" "$here/select_cases.py" "$root/cases/cases.jsonl.gz" "$out/inputs.jsonl"
target="${CARGO_TARGET_DIR:-$here/target}"
CARGO_TARGET_DIR="$target" cargo build --release -q --manifest-path "$here/Cargo.toml"
for i in 1 2 3 4 5; do
  "$py" "$here/bench.py" "$out/inputs.jsonl" "$out/python-$i.json"
  "$target/release/humanize-bench" "$out/inputs.jsonl" "$out/rust-$i.json"
done
"$py" "$here/summary.py" "$out"
