#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Roadtrip on two Android phones (emulators), with the NodusRetis app's node on each.
#
#   tests/android/run.sh <roadtrip.apk> <screenshots folder>
#
# ROADTRIP_DEVICES: the adb serials of the two phones (« emulator-5554,emulator-5556 »).
# Each phone has the NodusRetis app, signed with the key of the Roadtrip APK, opened once
# (its node has an identity). ANDROID_HOME: the SDK (adb). The APK is a test build
# (ROADTRIP_WEB_DEBUG=1): the test drives its page through the Chrome DevTools protocol.
#
# Each phone gets a synthetic position (two points 1.4 km apart in Florence), never a
# real one. Prints one `RA-xx PASSED/FAILED` line per check and exits 1 if one failed.
set -euo pipefail

apk="${1:?the Roadtrip APK}"
shots="${2:?screenshots folder}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
: "${ANDROID_HOME:?the Android SDK}" "${ROADTRIP_DEVICES:?two adb serials}"
adb_bin="$ANDROID_HOME/platform-tools/adb"
# A phone that no longer answers makes adb wait forever: each order has a longest time.
adb() {
  local rc=0
  timeout 300 "$adb_bin" "$@" || rc=$?
  if ((rc == 124)); then
    echo "the phone does not answer: « adb $* » stopped after 300 s" >&2
    exit 1
  fi
  return "$rc"
}
IFS=, read -r dev_a dev_b <<<"$ROADTRIP_DEVICES"
[[ -n "$dev_a" && -n "$dev_b" ]] || { echo "ROADTRIP_DEVICES: two serials" >&2; exit 1; }
pkg=org.nodusretis.roadtrip
mkdir -p "$shots"

free_port() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'
}

declare -A where=([a]="11.2558 43.7696" [b]="11.2658 43.7796")
declare -A dev=([a]="$dev_a" [b]="$dev_b")
declare -A cdp
forwards=()
fin() { for f in "${forwards[@]}"; do adb -s "${f%%=*}" forward --remove "tcp:${f#*=}" 2>/dev/null || true; done; }
trap fin EXIT

for n in a b; do
  d="${dev[$n]}"
  echo "== rt-$n on $d"
  adb -s "$d" wait-for-device
  adb -s "$d" shell pm list packages | grep -q 'org.nodusretis.b2' \
    || { echo "$d: no NodusRetis app" >&2; exit 1; }
  adb -s "$d" install -r "$apk" >/dev/null
  for p in ACCESS_FINE_LOCATION RECORD_AUDIO POST_NOTIFICATIONS; do
    adb -s "$d" shell pm grant "$pkg" "android.permission.$p" 2>/dev/null || true
  done
  # shellcheck disable=SC2086
  adb -s "$d" emu geo fix ${where[$n]} >/dev/null
  adb -s "$d" shell am force-stop "$pkg"
  adb -s "$d" shell am start -n "$pkg/.MainActivity" >/dev/null
  pid=""
  for _ in $(seq 1 30); do
    pid="$(adb -s "$d" shell pidof "$pkg" | tr -d '\r')"
    [[ -n "$pid" ]] && break
    sleep 1
  done
  [[ -n "$pid" ]] || { echo "$d: Roadtrip does not start" >&2; exit 1; }
  port=$(free_port)
  for _ in $(seq 1 30); do
    adb -s "$d" forward "tcp:$port" "localabstract:webview_devtools_remote_$pid" >/dev/null 2>&1 && break
    sleep 1
  done
  forwards+=("$d=$port")
  cdp[$n]="http://127.0.0.1:$port"
done

py="${PLAYWRIGHT_PYTHON:-}"
if [[ -z "$py" ]]; then
  venv="$root/target/two-nodes/venv"
  if [[ ! -x "$venv/bin/python" ]] || ! "$venv/bin/python" -c 'import playwright' 2>/dev/null; then
    python3 -m venv "$venv"
    "$venv/bin/pip" install --quiet playwright
  fi
  py="$venv/bin/python"
fi
password=$(head -c 12 /dev/urandom | od -An -tx1 | tr -d ' \n')
RT_PASSWORD="$password" "$py" "$root/tests/android/android.py" "${cdp[a]}" "${cdp[b]}" "#rt-test" "$shots"
