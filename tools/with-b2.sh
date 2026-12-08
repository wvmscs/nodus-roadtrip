#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs a command (cargo or dx) on the app, apps/roadtrip, with the B2 libraries, e.g.
#
#   tools/with-b2.sh cargo test --locked
#   tools/with-b2.sh dx bundle --platform android --features mobile --release --locked
#
# The app uses the B2 libraries of nodus-retis at the commit written in its Cargo.toml.
# B2_SRC names a git repository of nodus-retis on this machine that has this commit: the
# libraries come from a copy of that commit (in ROADTRIP_CACHE, default
# ~/.cache/nodus-roadtrip, made once), and apps/roadtrip/Cargo.lock pins every other
# dependency. The copy is outside this repository: cargo would take this repository's
# workspace for the B2 crates inside it. The command runs in a
# copy of the app's folder whose manifest has path dependencies to that copy (cargo would
# fetch a git source even to patch it); its outputs stay in apps/roadtrip/target.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/apps/roadtrip"
revs="$(sed -n 's/.*git = "https:\/\/github.com\/wvmscs\/nodus-retis", rev = "\([0-9a-f]*\)".*/\1/p' "$app/Cargo.toml" | sort -u)"
# One commit: one line (not « wc -l », whose output macOS pads with spaces).
[[ -n "$revs" && "$revs" != *$'\n'* ]] \
  || { echo "apps/roadtrip/Cargo.toml: the nodus-retis dependencies need one commit" >&2; exit 1; }
rev="$revs"
: "${B2_SRC:?a git repository of nodus-retis that has commit $rev}"
git -C "$B2_SRC" cat-file -e "$rev^{commit}" 2>/dev/null \
  || { echo "B2_SRC=$B2_SRC: no commit $rev there" >&2; exit 1; }
cache="${ROADTRIP_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/nodus-roadtrip}"
case "$cache/" in "$root"/*) echo "ROADTRIP_CACHE must be outside $root" >&2; exit 1 ;; esac
src="$cache/nodus-retis-$rev"
if [[ ! -d "$src/crates" ]]; then
  rm -rf "$src"
  mkdir -p "$src"
  git -C "$B2_SRC" archive "$rev" | tar -x -C "$src"
fi
build="$cache/roadtrip-app-build"
rm -rf "$build"
mkdir -p "$build"
for entry in "$app"/* "$app"/.[!.]*; do
  [[ -e "$entry" ]] || continue
  case "$(basename "$entry")" in
    Cargo.toml | Cargo.lock | target) ;;
    # Hard links (a copy on another file system): dx takes an asset only inside the
    # crate's folder, once links are resolved.
    *) cp -al "$entry" "$build/" 2>/dev/null || cp -R "$entry" "$build/" ;;
  esac
done
cp "$app/Cargo.lock" "$build/Cargo.lock"
sed -E \
  -e "s#\{ git = \"https://github.com/wvmscs/nodus-retis\", rev = \"$rev\" \}#{ path = \"$src/crates/__CRATE__\" }#" \
  -e "s#path = \"\.\./\.\./crates/#path = \"$root/crates/#" \
  "$app/Cargo.toml" \
  | awk '/__CRATE__/ { split($0, a, " = "); sub(/__CRATE__/, a[1]) } { print }' >"$build/Cargo.toml"
if grep -q 'github.com/wvmscs/nodus-retis' "$build/Cargo.toml"; then
  echo "apps/roadtrip/Cargo.toml: a nodus-retis dependency not at $rev" >&2
  exit 1
fi
cd "$build"
status=0
CARGO_TARGET_DIR="$app/target" "$@" || status=$?
# A command that changed the lock file (a new dependency) gives it back to the app.
cmp -s "$build/Cargo.lock" "$app/Cargo.lock" || cp "$build/Cargo.lock" "$app/Cargo.lock"
exit "$status"
