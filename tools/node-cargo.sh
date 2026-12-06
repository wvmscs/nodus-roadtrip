#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs cargo on Roadtrip's node (apps/roadtrip-android/node) with its arguments, e.g.
#
#   tools/node-cargo.sh build --release --bin roadtrip-node
#
# The node uses the B2 libraries of nodus-retis at the commit written in its Cargo.toml.
# B2_SRC names a git repository of nodus-retis on this machine that has this commit: the
# libraries come from a copy of that commit (in ROADTRIP_CACHE, default target/, made
# once), and node/Cargo.lock pins every other dependency (cargo --locked).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/apps/roadtrip-android/node"
rev="$(sed -n 's/^b2-node = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)"
[[ -n "$rev" ]] || { echo "no nodus-retis commit in node/Cargo.toml" >&2; exit 1; }
: "${B2_SRC:?a git repository of nodus-retis that has commit $rev}"
git -C "$B2_SRC" cat-file -e "$rev^{commit}" 2>/dev/null \
  || { echo "B2_SRC=$B2_SRC: no commit $rev there" >&2; exit 1; }
cache="${ROADTRIP_CACHE:-$root/target}"
src="$cache/nodus-retis-$rev"
if [[ ! -d "$src/crates" ]]; then
  rm -rf "$src"
  mkdir -p "$src"
  git -C "$B2_SRC" archive "$rev" | tar -x -C "$src"
fi
# The manifest is copied with path dependencies to that copy (cargo would fetch a git
# source even to patch it), beside a link to the sources and the lock file; the outputs
# stay in node/target.
node="$PWD"
build="$cache/roadtrip-node-build"
mkdir -p "$build"
ln -sfn "$node/src" "$build/src"
cp "$node/Cargo.lock" "$build/Cargo.lock"
sed -E "s#\{ git = \"https://github.com/wvmscs/nodus-retis\", rev = \"$rev\" \}#{ path = \"$src/crates/__CRATE__\" }#" Cargo.toml \
  | awk '/__CRATE__/ { split($0, a, " = "); sub(/__CRATE__/, a[1]) } { print }' >"$build/Cargo.toml"
if grep -q 'github.com/wvmscs/nodus-retis' "$build/Cargo.toml"; then
  echo "node/Cargo.toml: a nodus-retis dependency not at $rev" >&2
  exit 1
fi
cd "$build"
CARGO_TARGET_DIR="$node/target" exec cargo "$@" --locked
