#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Roadtrip for Android: the page (apps/roadtrip, dx bundle), put into the app's
# assets (b2-page, where the NodusRetis app reads it), then the APK, signed.
#
#   tools/android-build.sh <output folder>
#
# Needs: ANDROID_HOME (SDK with build-tools), a JDK 17, dx (the version of the lock file),
# and the signing key in the environment: ROADTRIP_KEYSTORE (path), ROADTRIP_KEYSTORE_PASS,
# ROADTRIP_KEY_ALIAS. The key must be the one of the NodusRetis app installed beside it:
# Android lets only an app of the same key use NodusRetis's node.
set -euo pipefail

out="${1:?output folder}"
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${ANDROID_HOME:?the Android SDK}"
: "${ROADTRIP_KEYSTORE:?the signing key}" "${ROADTRIP_KEYSTORE_PASS:?}" "${ROADTRIP_KEY_ALIAS:?}"
mkdir -p "$out"

echo "== page"
python3 "$root/tools/vosk-models.py" "${ROADTRIP_CACHE:-$root/target}/vosk-models"
cd "$root/apps/roadtrip"
rm -rf target/dx
dx bundle --platform web --release
page="$(find "$PWD/target/dx" -type d -path '*release/web/public' | head -n 1)"
[[ -s "$page/index.html" ]] || { echo "no web bundle" >&2; exit 1; }
assets="$root/apps/roadtrip-android/app/src/main/assets/b2-page"
rm -rf "$assets"
mkdir -p "$assets"
cp -R "$page/." "$assets/"

echo "== APK"
cd "$root/apps/roadtrip-android"
./gradlew --quiet assembleRelease
bt="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n 1)"
unsigned="$(find app/build/outputs/apk/release -name '*.apk' | head -n 1)"
"$bt/zipalign" -f 4 "$unsigned" "$out/aligned.apk"
"$bt/apksigner" sign --ks "$ROADTRIP_KEYSTORE" --ks-pass env:ROADTRIP_KEYSTORE_PASS \
  --ks-key-alias "$ROADTRIP_KEY_ALIAS" --out "$out/roadtrip.apk" "$out/aligned.apk"
rm -f "$out/aligned.apk" "$out/roadtrip.apk.idsig"
"$bt/apksigner" verify "$out/roadtrip.apk"
ls -l "$out/roadtrip.apk"
