#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs cargo on Roadtrip's node (apps/roadtrip-android/node) with its arguments, e.g.
#
#   tools/node-cargo.sh build --release --bin roadtrip-node
#
# The node uses the B2 libraries of nodus-retis at the commit written in its Cargo.toml.
# Cargo fetches them, or, when B2_SRC names a git repository of nodus-retis on this
# machine that has this commit, takes them from there (a copy of that commit in
# ROADTRIP_CACHE, default target/, made once).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/apps/roadtrip-android/node"
rev="$(sed -n 's/^b2-node = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)"
[[ -n "$rev" ]] || { echo "no nodus-retis commit in node/Cargo.toml" >&2; exit 1; }
patch=()
if [[ -n "${B2_SRC:-}" ]]; then
  git -C "$B2_SRC" cat-file -e "$rev^{commit}" 2>/dev/null \
    || { echo "B2_SRC=$B2_SRC: no commit $rev there" >&2; exit 1; }
  src="${ROADTRIP_CACHE:-$root/target}/nodus-retis-$rev"
  if [[ ! -d "$src/crates" ]]; then
    rm -rf "$src"
    mkdir -p "$src"
    git -C "$B2_SRC" archive "$rev" | tar -x -C "$src"
  fi
  for c in b2-app-node b2-node b2-web; do
    patch+=(--config "patch.\"https://github.com/wvmscs/nodus-retis\".$c.path=\"$src/crates/$c\"")
  done
fi
exec cargo "$@" "${patch[@]}"
