#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Roadtrip for Android: the page (apps/roadtrip, dx bundle) into the app's assets
# (b2-page), Roadtrip's B2 node (apps/roadtrip-android/node) for the phones (arm64-v8a) and
# the emulators (x86_64), then the APK, signed.
#
#   tools/android-build.sh <output folder>
#
# Needs: ANDROID_HOME (SDK with build-tools and the NDK 27.2.12479018), a JDK 17, dx (the version of the
# lock file), rustup, and the signing key in the environment: ROADTRIP_KEYSTORE (path),
# ROADTRIP_KEYSTORE_PASS, ROADTRIP_KEY_ALIAS.
# The node uses the B2 libraries of nodus-retis: see tools/node-cargo.sh (B2_SRC).
# Output: <output folder>/roadtrip.apk, named « <version> <commit> (built <date>) ».
set -euo pipefail

out="${1:?output folder}"
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${ANDROID_HOME:?the Android SDK}"
: "${ROADTRIP_KEYSTORE:?the signing key}" "${ROADTRIP_KEYSTORE_PASS:?}" "${ROADTRIP_KEY_ALIAS:?}"
mkdir -p "$out"
android="$root/apps/roadtrip-android"

echo "== page"
python3 "$root/tools/vosk-models.py" "${ROADTRIP_CACHE:-$root/target}/vosk-models"
cd "$root/apps/roadtrip"
rm -rf target/dx
dx bundle --platform web --release
page="$(find "$PWD/target/dx" -type d -path '*release/web/public' | head -n 1)"
[[ -s "$page/index.html" ]] || { echo "no web bundle" >&2; exit 1; }
assets="$android/app/src/main/assets/b2-page"
rm -rf "$assets"
mkdir -p "$assets"
cp -R "$page/." "$assets/"

echo "== node"
# The NDK of the B2 apps (r27c).
ndk="$ANDROID_HOME/ndk/27.2.12479018"
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
[[ -d "$bin" ]] || { echo "NDK 27.2.12479018 missing: sdkmanager --install \"ndk;27.2.12479018\"" >&2; exit 1; }
api=26
jni="$android/app/src/main/jniLibs"
rm -rf "$jni"
for pair in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
  target="${pair%%:*}" abi="${pair##*:}"
  rustup target add "$target" >/dev/null
  up="$(echo "$target" | tr 'a-z-' 'A-Z_')"
  low="${target//-/_}"
  export "CARGO_TARGET_${up}_LINKER=$bin/$target$api-clang"
  export "CC_${low}=$bin/$target$api-clang" "CXX_${low}=$bin/$target$api-clang++" "AR_${low}=$bin/llvm-ar"
  "$root/tools/node-cargo.sh" build --release --lib --target "$target"
  mkdir -p "$jni/$abi"
  cp "$android/node/target/$target/release/libroadtrip_node.so" "$jni/$abi/"
done

echo "== APK"
cd "$android"
commit="$(git -C "$root" rev-parse --short=12 HEAD)"
export ROADTRIP_VERSION_NAME="${ROADTRIP_VERSION_NAME:-0.1.0} $commit (built $(date -u +%Y-%m-%d))"
# Android installs an update only with a greater versionCode: the number of commits of the
# history, which grows with each commit of main. No counter is kept anywhere.
[[ "$(git -C "$root" rev-parse --is-shallow-repository)" == false ]] \
  || { echo "a shallow clone: the versionCode needs the whole history (git fetch --unshallow)" >&2; exit 1; }
ROADTRIP_VERSION_CODE="$(git -C "$root" rev-list --count HEAD)"
export ROADTRIP_VERSION_CODE
./gradlew --quiet assembleRelease
bt="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n 1)"
unsigned="$(find app/build/outputs/apk/release -name '*.apk' | head -n 1)"
"$bt/zipalign" -f 4 "$unsigned" "$out/aligned.apk"
"$bt/apksigner" sign --ks "$ROADTRIP_KEYSTORE" --ks-pass env:ROADTRIP_KEYSTORE_PASS \
  --ks-key-alias "$ROADTRIP_KEY_ALIAS" --out "$out/roadtrip.apk" "$out/aligned.apk"
rm -f "$out/aligned.apk" "$out/roadtrip.apk.idsig"
"$bt/apksigner" verify "$out/roadtrip.apk"
echo "Roadtrip $ROADTRIP_VERSION_NAME"
ls -l "$out/roadtrip.apk"
