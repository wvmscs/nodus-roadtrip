#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The Roadtrip app between two real B2 nodes, as its users run it: each node serves the
# app with `b2 web --page`, and a browser on each page shares the position, the voice and
# the texts with the group. See README.md in this folder.
#
#   B2=<path of the b2 binary> tests/two-nodes/run.sh [<screenshots folder>]
#
# Inputs
#   B2           the `b2` binary to test (built from wvmscs/nodus-retis, release).
#   ROADTRIP_NODE  optional: the node that Roadtrip carries on phones, built for this
#                computer (apps/roadtrip-android/node, program roadtrip-node). rt-a is
#                then this node, as on a phone (it serves the page itself), and rt-b a
#                `b2` node with `b2 web`.
#   PLAYWRIGHT_PYTHON  optional: a Python that has Playwright; otherwise one is made in
#                target/two-nodes/venv.
#   <screenshots folder>  default: target/two-nodes/shots.
#
# Output: one `RT-xx PASSED/FAILED` line per check, the voice delay; exit 1 if a check
# failed. The nodes, their logs and the access codes are in a temporary folder removed at
# the end; nothing stays running.
set -euo pipefail

if [[ -z "${B2:-}" ]]; then
  echo "B2 is not set: the path of the b2 binary is needed" >&2
  exit 1
elif [[ ! -x "$B2" ]]; then
  echo "B2=$B2: no executable file there" >&2
  ls -l "$B2" >&2 || true
  exit 1
fi
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/tests/two-nodes"
keep="$root/target/two-nodes"
shots="${1:-$keep/shots}"
mkdir -p "$keep" "$shots"
"$B2" --version

echo "== Roadtrip app (web, release)"
cd "$root/apps/roadtrip"
rustup target add wasm32-unknown-unknown >/dev/null
id="$(cargo pkgid dioxus)"
ver="${id##*@}"
if ! dx --version 2>/dev/null | grep -qF "$ver"; then
  if command -v cargo-binstall >/dev/null; then
    cargo binstall -y --force "dioxus-cli@$ver"
  else
    cargo install --locked --force dioxus-cli --version "$ver"
  fi
fi
python3 "$root/tools/vosk-models.py" "$keep/vosk-models"
rm -rf target/dx
dx bundle --platform web --release
page="$(find "$PWD/target/dx" -type d -path '*release/web/public' | head -n 1)"
[[ -n "$page" && -s "$page/index.html" ]] || { echo "no web bundle under target/dx" >&2; exit 1; }
cd "$root"

work=$(mktemp -d)
pids=()
fin() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$work"
}
trap fin EXIT

free_port() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'
}
direct=$(free_port)
code_a=$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')
code_b=$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')
password=$(head -c 12 /dev/urandom | od -An -tx1 | tr -d ' \n')
channel="#rt-test"

node() { "$B2" -d "$work/$1" "${@:2}"; }
q() { "$B2" -d "$work/$1" --json "${@:2}" 2>/dev/null; }
wait_for() { # seconds, command...
  local n=$1; shift
  for ((i = 0; i < n; i++)); do "$@" && return 0; sleep 1; done
  return 1
}
has_peer() {
  q "$1" peers | python3 -c 'import json,sys; sys.exit(0 if any(p["nickname"]==sys.argv[1] for p in json.load(sys.stdin)) else 1)' "$2" 2>/dev/null
}

declare -A web_port
echo "== nodes rt-a and rt-b (direct transport on the loopback)"
if [[ -n "${ROADTRIP_NODE:-}" ]]; then
  # rt-a is Roadtrip's own node, as on a phone: it serves the page at a port and with a
  # code of its own, which it writes out.
  "$ROADTRIP_NODE" --data "$work/a" --page "$page" --nickname rt-a \
    --listen "127.0.0.1:$direct" --no-internet >"$work/a.log" 2>&1 &
  rt_a_pid=$!
  pids+=($!)
  started() { grep -q '^code ' "$work/a.log"; }
  wait_for 60 started || { echo "roadtrip-node does not start"; cat "$work/a.log"; exit 1; }
  url_a="$(sed -n 's/^url //p' "$work/a.log")"
  code_a="$(sed -n 's/^code //p' "$work/a.log")"
  web_port[a]="${url_a##*:}"
  web_port[a]="${web_port[a]%/}"
  echo "rt-a: roadtrip-node, page on port ${web_port[a]}"
else
  node a init --nickname rt-a >/dev/null
  node a run --listen "127.0.0.1:$direct" >"$work/a.log" 2>&1 &
  pids+=($!)
fi
node b init --nickname rt-b >/dev/null
sleep 2
node b run --connect "127.0.0.1:$direct" >"$work/b.log" 2>&1 &
pids+=($!)
wait_for 90 has_peer a rt-b || { echo "rt-a does not see rt-b"; tail -n 30 "$work"/*.log; exit 1; }
wait_for 90 has_peer b rt-a || { echo "rt-b does not see rt-a"; tail -n 30 "$work"/*.log; exit 1; }
# rt-b's events, to see the app data that reaches its node (RT-03).
node b --json events >"$work/b-events.jsonl" 2>&1 &
pids+=($!)

webs=(a b)
[[ -n "${ROADTRIP_NODE:-}" ]] && webs=(b)
for n in "${webs[@]}"; do
  web_port[$n]=$(free_port)
  code_var="code_$n"
  B2_WEB_CODE="${!code_var}" node "$n" web --http --listen "127.0.0.1:${web_port[$n]}" \
    --page "$page" --role admin >"$work/web-$n.log" 2>&1 &
  pids+=($!)
done
up() { curl -fsS -o /dev/null "http://127.0.0.1:${web_port[$1]}/"; }
for n in a b; do wait_for 30 up "$n" || { echo "the page of rt-$n does not answer"; cat "$work/web-$n.log" "$work/$n.log" 2>/dev/null | tail -n 30; exit 1; }; done

echo "== both nodes join $channel (with a password)"
for n in a b; do
  url="http://127.0.0.1:${web_port[$n]}"
  code_var="code_$n"
  curl -fsS -c "$work/jar-$n" -H "Origin: $url" -H 'Content-Type: application/json' \
    -d "{\"code\":\"${!code_var}\"}" "$url/api/login" >/dev/null
  curl -fsS -b "$work/jar-$n" -H "Origin: $url" -H 'Content-Type: application/json' \
    -d "{\"action\":\"join\",\"channel\":\"$channel\",\"password\":\"$password\"}" "$url/api/action" >/dev/null
done
sleep 3

echo "== the pages"
py="${PLAYWRIGHT_PYTHON:-}"
if [[ -z "$py" ]]; then
  venv="$keep/venv"
  if [[ ! -x "$venv/bin/python" ]] || ! "$venv/bin/python" -c 'import playwright' 2>/dev/null; then
    python3 -m venv "$venv"
    "$venv/bin/pip" install --quiet playwright
  fi
  py="$venv/bin/python"
fi
"$py" -m playwright install chromium >/dev/null
status=0
RT_CODE_A="$code_a" RT_CODE_B="$code_b" "$py" "$here/two_nodes.py" \
  "http://127.0.0.1:${web_port[a]}/" "http://127.0.0.1:${web_port[b]}/" "$channel" "$shots" || status=1

if grep -q 'org.nodusretis.roadtrip' "$work/b-events.jsonl" 2>/dev/null; then
  echo "RT-03 PASSED  rt-b's node received app data of org.nodusretis.roadtrip"
else
  echo "RT-03 FAILED  rt-b's node received no app data of org.nodusretis.roadtrip"
  echo "-- rt-b events (last lines)"
  tail -n 20 "$work/b-events.jsonl" || true
  status=1
fi

if [[ -n "${ROADTRIP_NODE:-}" ]]; then
  # The update of the app on a phone: a new program on the same folder (A-update of
  # docs/android.md). The node keeps its identity and its groups.
  field() { python3 -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"; }
  before="$(q a status | field fingerprint)"
  kill "$rt_a_pid"
  wait "$rt_a_pid" 2>/dev/null || true
  "$ROADTRIP_NODE" --data "$work/a" --page "$page" --nickname other \
    --listen "127.0.0.1:$direct" --no-internet >"$work/a2.log" 2>&1 &
  pids+=($!)
  started2() { grep -q '^code ' "$work/a2.log"; }
  after=""
  if wait_for 60 started2; then after="$(q a status | field fingerprint || true)"; fi
  if [[ -n "$before" && "$after" == "$before" ]] && q a channels | grep -qF "$channel"; then
    echo "RT-13 PASSED  rt-a started again on its folder: same identity, still in $channel"
  else
    echo "RT-13 FAILED  rt-a started again: identity « $before » then « $after », or $channel lost"
    tail -n 15 "$work/a2.log" || true
    status=1
  fi
fi
echo "screenshots in $shots"

if [[ $status != 0 ]]; then
  echo "-- logs (last lines)"
  for f in a.log b.log web-a.log web-b.log; do echo "--- $f"; tail -n 15 "$work/$f" || true; done
fi
exit $status
