#!/usr/bin/env bash
# Replays every recorded humanize case against the Rust crate through rust-anything, then runs its
# gate. Needs rust-anything 5.1.1 (`npm i -g rust-anything@5.1.1` or
# `brew install erkamyaman/tap/rust-anything`), Python 3.11+ and a Rust toolchain.
# Usage: scripts/verify.sh [folder]   (the folder setup-original.sh used)
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
dest="${1:-$here/target/original/humanize}"
"$here/scripts/setup-original.sh" "$dest"
cd "$dest"
export PATH="$dest/.venv/bin:$PATH" TZ=UTC
rust-anything build rust/humanize
rust-anything diff rust/humanize
rust-anything gate rust/humanize
