#!/usr/bin/env bash
# Builds the humanize side the cases were recorded from: humanize at tag 4.17.0 in a Python venv
# with its translations compiled, original/humanize_verify.py as src/humanize_verify.py, its tests
# routed through the adapter (original/conftest.py), and the PyO3 bridge (bridge/) at
# rust/humanize. Needs git and Python 3.11+ (`PYTHON=python3.13` to pick one).
# Usage: scripts/setup-original.sh [folder]   (default: target/original/humanize)
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
dest="${1:-$here/target/original/humanize}"
tag="4.17.0"
commit="a95004512dde4e8f0269946bb4af754382347441"

if [ ! -d "$dest/.git" ]; then
  mkdir -p "$(dirname "$dest")"
  git -c advice.detachedHead=false clone --quiet --branch "$tag" --depth 1 \
    https://github.com/python-humanize/humanize "$dest"
fi
cd "$dest"
test "$(git rev-parse HEAD)" = "$commit" || { echo "expected $commit at $tag" >&2; exit 1; }
if [ ! -x .venv/bin/python3 ]; then
  "${PYTHON:-python3}" -m venv .venv
fi
.venv/bin/python3 -m pip install --quiet --disable-pip-version-check -e ".[tests]" babel
.venv/bin/pybabel --quiet compile --directory src/humanize/locale --domain humanize
cp "$here/original/humanize_verify.py" src/humanize_verify.py
cp "$here/original/conftest.py" tests/conftest.py

mkdir -p rust
rm -rf rust/humanize
cp -R "$here/bridge" rust/humanize
sed -i.bak "s#^python-humanize-verify = { path = .* }#python-humanize-verify = { path = \"$here/verify\" }#" rust/humanize/Cargo.toml
rm rust/humanize/Cargo.toml.bak
gunzip -c "$here/cases/cases.jsonl.gz" > rust/humanize/cases.jsonl
gunzip -c "$here/cases/inputs.jsonl.gz" > rust/humanize/inputs.jsonl
echo "humanize $tag ready at $dest"
