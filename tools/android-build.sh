#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Roadtrip for Android (docs/android.md): the app apps/roadtrip with the feature
# `mobile` (the native screen and the app's own B2 node), for the phones (arm64-v8a) and
# the emulators (x86_64), the Vosk models in its assets, then one APK, signed.
#
#   tools/android-build.sh <output folder>
#
# Needs: ANDROID_HOME (SDK with the NDK 27.2.12479018; build-tools 35.0.0 installed if missing), a JDK 17
# (JAVA_HOME), rustup, dx of the version of the lock file, B2_SRC (see tools/with-b2.sh),
# the whole git history (the version code), and the signing key in the environment:
# ROADTRIP_KEYSTORE (path), ROADTRIP_KEYSTORE_PASS, ROADTRIP_KEY_ALIAS.
# Output: <output folder>/roadtrip.apk, named « <version> <commit> (built <date>) ».
set -euo pipefail

out="$(mkdir -p "${1:?output folder}" && cd "$1" && pwd)"
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/apps/roadtrip"
: "${ANDROID_HOME:?the Android SDK}"
: "${ROADTRIP_KEYSTORE:?the signing key}" "${ROADTRIP_KEYSTORE_PASS:?}" "${ROADTRIP_KEY_ALIAS:?}"

# The NDK of the B2 apps (r27c); dx finds it through these variables.
ndk="$ANDROID_HOME/ndk/27.2.12479018"
[[ -d "$ndk/toolchains" ]] || { echo "NDK 27.2.12479018 missing: sdkmanager --install \"ndk;27.2.12479018\"" >&2; exit 1; }
export ANDROID_NDK_HOME="$ndk" NDK_HOME="$ndk"
# The build-tools of zipalign and apksigner: zipalign knows 16 KB pages (-P) from 35.0.0.
# Missing, they are installed in the SDK by its sdkmanager, as the Android Gradle plugin
# does for the parts it needs.
bt="$ANDROID_HOME/build-tools/35.0.0"
if [[ ! -x "$bt/zipalign" ]]; then
  sdkmanager="$(ls "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager 2>/dev/null | sort -V | tail -n 1)"
  [[ -n "$sdkmanager" ]] || { echo "build-tools 35.0.0 missing and no sdkmanager in $ANDROID_HOME/cmdline-tools" >&2; exit 1; }
  echo "installing build-tools 35.0.0 with $sdkmanager"
  "$sdkmanager" --sdk_root="$ANDROID_HOME" --install "build-tools;35.0.0"
fi
llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
# The tools of the checks of A12, before the long build.
# zipalign is tried with -P on a small zip: its exit status says if it knows the option.
python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1], "w").writestr("a", "a")' "$out/probe.zip"
"$bt/zipalign" -f -P 16 4 "$out/probe.zip" "$out/probe-aligned.zip" >/dev/null 2>&1 \
  || { echo "$bt/zipalign does not accept -P 16" >&2; exit 1; }
rm -f "$out/probe.zip" "$out/probe-aligned.zip"
[[ -x "$llvm/llvm-readelf" ]] || { echo "no llvm-readelf in the NDK" >&2; exit 1; }

# dx of the lock file's dioxus.
want="$(awk '/^name = "dioxus"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' "$app/Cargo.lock")"
have="$(dx --version 2>/dev/null | awk '{ print $2 }' || true)"
[[ "$have" == "$want" ]] || { echo "dx $want needed (found « $have »): cargo install dioxus-cli --version $want --locked" >&2; exit 1; }

# Android installs an update only with a greater versionCode: the number of commits of the
# history, which grows with each commit of main. No counter is kept anywhere.
[[ "$(git -C "$root" rev-parse --is-shallow-repository)" == false ]] \
  || { echo "a shallow clone: the versionCode needs the whole history (git fetch --unshallow)" >&2; exit 1; }
code="$(git -C "$root" rev-list --count HEAD)"
commit="$(git -C "$root" rev-parse --short=12 HEAD)"
version="$(sed -n '/^version = /{s/^version = "\(.*\)"/\1/p;q}' "$app/Cargo.toml")"
label="$version $commit (built $(date -u +%Y-%m-%d))"
echo "Roadtrip $label (code $code)"

# The pages of 16 KB (A12): the NDK r27 aligns on 4 KB by default.
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"

libs="$out/libs"
rm -rf "$libs"
gradle=""
# x86_64 first, kept aside; aarch64 last: its Gradle project makes the APK, with both.
for pair in x86_64-linux-android:x86_64 aarch64-linux-android:arm64-v8a; do
  triple="${pair%%:*}" abi="${pair##*:}"
  echo "== $abi ($triple)"
  rustup target add "$triple" >/dev/null
  rm -rf "$app/target/dx"
  # dx takes the renderer feature of the platform (`mobile`), as for the NodusRetis app.
  "$root/tools/with-b2.sh" dx bundle --platform android --release --target "$triple" --locked
  gradlew="$(find "$app/target/dx" -name gradlew -path '*release*' -print -quit)"
  [[ -n "$gradlew" ]] || { echo "no Gradle project under target/dx" >&2; exit 1; }
  gradle="$(dirname "$gradlew")"
  mkdir -p "$libs/$abi"
  cp "$gradle/app/src/main/jniLibs/$abi/"*.so "$libs/$abi/"
done
jni="$gradle/app/src/main/jniLibs"
rm -rf "$jni"
cp -R "$libs" "$jni"

echo "== Vosk models"
python3 "$root/tools/vosk-models.py" "${ROADTRIP_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/nodus-roadtrip}/vosk-models" \
  --android "$gradle/app/src/main/assets"

echo "== APK"
# dx writes versionCode 1 and the crate's version: the version of this build goes into its
# Gradle project, which then makes the release APK (signed below, not by Gradle). The APK
# keeps only the two ABIs of A12 (ndk.abiFilters): the JNA library brings others.
abis='ndk { abiFilters += listOf("arm64-v8a", "x86_64") }'
sed -i -E \
  -e "s/versionCode = [0-9]+/versionCode = $code/" \
  -e "s|versionName = \"[^\"]*\"|versionName = \"$label\"|" \
  -e '/abiFilters/d' \
  -e "/versionName = /a\\        $abis" \
  "$gradle/app/build.gradle.kts"
grep -E "applicationId|versionCode|versionName|minSdk|targetSdk|abiFilters" "$gradle/app/build.gradle.kts"
(cd "$gradle" && ./gradlew --quiet assembleRelease)
unsigned="$(find "$gradle/app/build/outputs/apk/release" -name '*.apk' -print -quit)"
[[ -n "$unsigned" ]] || { echo "no release APK" >&2; exit 1; }

echo "== checks (A12)"
fail=0
# Only arm64-v8a and x86_64 in the APK, whatever the Gradle settings say.
other="$(unzip -Z1 "$unsigned" | awk -F/ '$1 == "lib" && $2 != "arm64-v8a" && $2 != "x86_64" { print $2 }' | sort -u | tr '\n' ' ')"
[[ -z "$other" ]] || { echo "FAILED: other ABIs in the APK: $other" >&2; fail=1; }
for abi in arm64-v8a x86_64; do
  so="$(unzip -Z1 "$unsigned" | grep "^lib/$abi/" || true)"
  [[ -n "$so" ]] || { echo "FAILED: no lib/$abi in the APK" >&2; fail=1; continue; }
  echo "lib/$abi: $(tr '\n' ' ' <<<"$so")"
  for f in $so; do
    tmp="$(mktemp)"
    unzip -p "$unsigned" "$f" >"$tmp"
    # Each LOAD segment aligned on 16 KB (2**14) or more.
    bad=""
    for a in $("$llvm/llvm-readelf" -lW "$tmp" | awk '$1 == "LOAD" { print $NF }'); do
      (( a < 16384 )) && bad="$bad $a"
    done
    rm -f "$tmp"
    if [[ -n "$bad" ]]; then
      echo "FAILED: $f has LOAD segments aligned on $bad" >&2
      fail=1
    fi
  done
done
"$bt/zipalign" -f -P 16 4 "$unsigned" "$out/aligned.apk"
"$bt/zipalign" -c -P 16 4 "$out/aligned.apk" >/dev/null \
  || { echo "FAILED: the APK does not keep the libraries aligned on 16 KB" >&2; fail=1; }
[[ "$fail" == 0 ]] || exit 1
echo "16 KB pages: PASSED"

"$bt/apksigner" sign --ks "$ROADTRIP_KEYSTORE" --ks-pass env:ROADTRIP_KEYSTORE_PASS \
  --ks-key-alias "$ROADTRIP_KEY_ALIAS" --out "$out/roadtrip.apk" "$out/aligned.apk"
rm -rf "$out/aligned.apk" "$out/roadtrip.apk.idsig" "$libs"
"$bt/apksigner" verify "$out/roadtrip.apk"
"$bt/aapt2" dump badging "$out/roadtrip.apk" 2>/dev/null | grep -E "^package:|native-code|sdkVersion" || true
printf '%s\n' "$label" >"$out/roadtrip.apk.label"
echo "Roadtrip $label: $(du -h "$out/roadtrip.apk" | cut -f1)"
