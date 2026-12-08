#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Roadtrip for iPhone and iPad (docs/ios.md): the app apps/roadtrip with the feature
# `mobile` (the native screen, the app's own B2 node, Apple's frameworks through
# crates/roadtrip-ios), for aarch64-apple-ios, iOS 15 and later; signs it with the owner's
# development profile and installs it on the connected devices: devicectl for iOS 17 and
# later, ios-deploy (Homebrew) before. On the owner's Mac only (Apple's SDK, his signing
# identity).
#
#   tools/ios-build.sh --check     # what is missing, with the fix; builds nothing
#   tools/ios-build.sh             # build, sign, install
#   tools/ios-build.sh --install   # install the last signed build again
#
# Settings, from the environment:
#   B2_SRC                a git repository of nodus-retis (see tools/with-b2.sh)
#   ROADTRIP_IOS_PROFILE  development profile for org.nodusretis.roadtrip, or a wildcard
#                         one (default ~/.config/b2/Roadtrip_Dev.mobileprovision)
#   ROADTRIP_IOS_IDENTITY signing identity (default "Apple Development")
#   ROADTRIP_IOS_DEVICES  names or UDIDs, comma-separated (default: every connected one)
# Output: apps/roadtrip/target/ios-device/Roadtrip.app, named « <version> <commit> (built
# <date>) » in Roadtrip.app.label.
set -euo pipefail

[[ "$(uname -s)" == Darwin ]] || { echo "ios-build.sh runs on a Mac only" >&2; exit 1; }
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/apps/roadtrip"
bundle_id="org.nodusretis.roadtrip"
triple=aarch64-apple-ios
# The oldest device (I13): deployment_target of Dioxus.toml, the only place that sets it.
IPHONEOS_DEPLOYMENT_TARGET="$(sed -n 's/^deployment_target = "\(.*\)"$/\1/p' "$app/Dioxus.toml")"
[[ -n "$IPHONEOS_DEPLOYMENT_TARGET" ]] || { echo "no deployment_target in $app/Dioxus.toml" >&2; exit 1; }
export IPHONEOS_DEPLOYMENT_TARGET
profile="${ROADTRIP_IOS_PROFILE:-$HOME/.config/b2/Roadtrip_Dev.mobileprovision}"
identity="${ROADTRIP_IOS_IDENTITY:-Apple Development}"
work="$app/target/ios-device"
signed="$work/Roadtrip.app"
mode="${1:-build}"
mkdir -p "$work"

problems=0
ok() { echo "OK      $*"; }
bad() { echo "MISSING $*"; problems=$((problems + 1)); }

echo "== prerequisites"
if xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
  ok "$(xcodebuild -version | head -n 1), iOS SDK $(xcrun --sdk iphoneos --show-sdk-version)"
else
  bad "Xcode with the iOS SDK: install Xcode, open it once, then: sudo xcode-select -s /Applications/Xcode.app"
fi
if rustup target list --installed 2>/dev/null | grep -qx "$triple"; then
  ok "Rust target $triple"
else
  bad "Rust target $triple: rustup target add $triple"
fi
want="$(awk '/^name = "dioxus"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' "$app/Cargo.lock")"
have="$(dx --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$have" == "$want" ]]; then
  ok "dx $have"
else
  bad "dx $want (found « $have »): cargo install dioxus-cli --version $want --locked"
fi
if [[ -n "${B2_SRC:-}" ]]; then
  ok "B2_SRC=$B2_SRC"
else
  bad "B2_SRC: a git repository of nodus-retis, e.g. export B2_SRC=\$HOME/b2-macos"
fi
if security find-identity -v -p codesigning | grep -qF "$identity"; then
  ok "signing identity \"$identity\""
else
  bad "signing identity \"$identity\": Xcode > Settings > Accounts > Manage Certificates > + Apple Development"
fi
udids=""
if [[ -f "$profile" ]]; then
  security cms -D -i "$profile" >"$work/profile.plist"
  appid="$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:application-identifier' "$work/profile.plist")"
  expires="$(/usr/libexec/PlistBuddy -c 'Print :ExpirationDate' "$work/profile.plist")"
  udids="$(/usr/libexec/PlistBuddy -c 'Print :ProvisionedDevices' "$work/profile.plist" 2>/dev/null |
    grep -oE '[0-9A-Fa-f-]{20,}' || true)"
  # The App ID is « <team>.<identifier> ». Another app's identifier would replace that app
  # on the device: only Roadtrip's, or a wildcard.
  case "${appid#*.}" in
    "$bundle_id" | \*) ok "profile $(basename "$profile"): $appid, $(grep -c . <<<"$udids" || true) device(s), expires $expires" ;;
    *) bad "profile $profile is for ${appid#*.}: make one for $bundle_id (Apple Developer > Identifiers, then Profiles > iOS App Development)" ;;
  esac
else
  bad "development profile $profile (Apple Developer > Identifiers > + $bundle_id, then Profiles > + iOS App Development, with the iPhone and the iPad)"
fi

# The connected devices: "devicectl:<id>" (iOS 17 and later) or "ios-deploy:<UDID>".
find_devices() {
  devices=()
  local seen="" n=0 id name udid os kind
  want() { [[ -z "${ROADTRIP_IOS_DEVICES:-}" ]] || tr ',' '\n' <<<"$ROADTRIP_IOS_DEVICES" | grep -qixF -e "$1" -e "$2"; }
  in_profile() { grep -qixF "$1" <<<"$udids"; }
  xcrun devicectl list devices --json-output "$work/devices.json" >/dev/null 2>&1 || true
  while id="$(plutil -extract "result.devices.$n.identifier" raw "$work/devices.json" 2>/dev/null)"; do
    name="$(plutil -extract "result.devices.$n.deviceProperties.name" raw "$work/devices.json" 2>/dev/null || echo '?')"
    udid="$(plutil -extract "result.devices.$n.hardwareProperties.udid" raw "$work/devices.json" 2>/dev/null || echo '?')"
    os="$(plutil -extract "result.devices.$n.deviceProperties.osVersionNumber" raw "$work/devices.json" 2>/dev/null || echo 0)"
    local transport mode_dev
    transport="$(plutil -extract "result.devices.$n.connectionProperties.transportType" raw "$work/devices.json" 2>/dev/null || true)"
    mode_dev="$(plutil -extract "result.devices.$n.deviceProperties.developerModeStatus" raw "$work/devices.json" 2>/dev/null || echo '?')"
    kind="$(plutil -extract "result.devices.$n.hardwareProperties.deviceType" raw "$work/devices.json" 2>/dev/null || true)"
    n=$((n + 1))
    # Only phones and tablets: devicectl also lists the Apple TV, HomePod or Watch nearby.
    [[ "$kind" == iPhone || "$kind" == iPad ]] || continue
    [[ -n "$transport" ]] || continue
    ((${os%%.*} >= 17)) 2>/dev/null || continue
    want "$name" "$udid" || continue
    seen+="$udid"$'\n'
    if ! in_profile "$udid"; then
      bad "\"$name\" (UDID $udid): not in the profile; add it on Apple Developer > Devices, then download the profile again"
    elif [[ "$mode_dev" != enabled ]]; then
      bad "\"$name\": Developer Mode is $mode_dev (Settings > Privacy & Security > Developer Mode)"
    else
      ok "\"$name\" iOS $os"
      devices+=("devicectl:$id")
    fi
  done
  if command -v ios-deploy >/dev/null; then
    while IFS= read -r found; do
      udid="$(sed -E 's/.*Found ([0-9A-Fa-f-]+) .*/\1/' <<<"$found")"
      name="$(sed -nE "s/.*a\.k\.a\. '(.*)' connected.*/\1/p" <<<"$found")"
      grep -qixF "$udid" <<<"$seen" && continue
      grep -qE '\([^,]*, (iPhone|iPad)' <<<"$found" || continue
      want "$name" "$udid" || continue
      seen+="$udid"$'\n'
      if in_profile "$udid"; then
        ok "\"$name\" (before iOS 17), through ios-deploy"
        devices+=("ios-deploy:$udid")
      else
        bad "\"$name\" (UDID $udid): not in the profile"
      fi
    done < <(ios-deploy --detect --timeout 5 2>/dev/null | grep -E 'Found [0-9A-Fa-f-]+ ' || true)
  else
    echo "note    ios-deploy not installed: a device before iOS 17 is not seen (brew install ios-deploy)"
  fi
  [[ -n "$seen" ]] || bad "no device: connect the iPhone or the iPad by cable, unlock it, answer « Trust »"
}

if [[ "$mode" == --check ]]; then
  echo "== devices"
  find_devices
  ((problems == 0)) || { echo "ios-build: $problems item(s) to fix"; exit 1; }
  echo "ios-build: ready"
  exit 0
fi
((problems == 0)) || { echo "ios-build: $problems item(s) to fix" >&2; exit 1; }

if [[ "$mode" != --install ]]; then
  echo "== build"
  [[ "$(git -C "$root" rev-parse --is-shallow-repository)" == false ]] \
    || { echo "a shallow clone: the build number needs the whole history (git fetch --unshallow)" >&2; exit 1; }
  code="$(git -C "$root" rev-list --count HEAD)"
  commit="$(git -C "$root" rev-parse --short=12 HEAD)"
  # awk, not sed: macOS's sed refuses « {…;q} » (a « ; » is needed before « } »).
  version="$(awk -F'"' '/^version = / { print $2; exit }' "$app/Cargo.toml")"
  [[ -n "$version" ]] || { echo "no version in $app/Cargo.toml" >&2; exit 1; }
  label="$version $commit (built $(date -u +%Y-%m-%d))"
  echo "Roadtrip $label (build $code)"
  rm -rf "$app/target/dx/roadtrip/release/ios"
  (cd "$app" && "$root/tools/with-b2.sh" dx build --platform ios --release --target "$triple" --locked)
  built="$(find "$app/target/dx" -path '*release/ios*' -name '*.app' -type d -maxdepth 8 -print -quit)"
  [[ -n "$built" ]] || { echo "no .app under $app/target/dx" >&2; exit 1; }
  rm -rf "$signed"
  ditto "$built" "$signed"

  echo "== sign"
  plist="$signed/Info.plist"
  /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $bundle_id" "$plist"
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$plist"
  /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $code" "$plist"
  /usr/libexec/PlistBuddy -c "Delete :MinimumOSVersion" "$plist" 2>/dev/null || true
  /usr/libexec/PlistBuddy -c "Add :MinimumOSVersion string $IPHONEOS_DEPLOYMENT_TARGET" "$plist"
  # The texts of iOS's questions in each language (I8): ios/<lang>.lproj/InfoPlist.strings.
  for strings in "$app"/ios/*.lproj/InfoPlist.strings; do
    lproj="$(basename "$(dirname "$strings")")"
    mkdir -p "$signed/$lproj"
    plutil -lint "$strings" >/dev/null
    cp "$strings" "$signed/$lproj/InfoPlist.strings"
  done
  cp "$profile" "$signed/embedded.mobileprovision"
  /usr/libexec/PlistBuddy -x -c 'Print :Entitlements' "$work/profile.plist" >"$work/entitlements.plist"
  # Nested code first: iOS refuses an app whose libraries are not signed.
  find "$signed" -mindepth 1 \( -name '*.dylib' -o -name '*.framework' \) -prune -print |
    while IFS= read -r nested; do codesign --force --sign "$identity" "$nested"; done
  codesign --force --sign "$identity" --entitlements "$work/entitlements.plist" "$signed"
  codesign --verify --strict "$signed"
  /usr/libexec/PlistBuddy -c 'Print :MinimumOSVersion' "$plist" | grep -qx "$IPHONEOS_DEPLOYMENT_TARGET"
  echo "MinimumOSVersion $(/usr/libexec/PlistBuddy -c 'Print :MinimumOSVersion' "$plist"), texts: $(cd "$signed" && ls -d *.lproj | tr '\n' ' ')"
  printf '%s\n' "$label" >"$work/Roadtrip.app.label"
  echo "signed: $signed, $label, $(du -sh "$signed" | cut -f1)"
fi

[[ -d "$signed" ]] || { echo "no signed build: run tools/ios-build.sh first" >&2; exit 1; }
echo "== devices"
find_devices
((problems == 0 && ${#devices[@]} > 0)) || { echo "ios-build: fix the above, then: tools/ios-build.sh --install" >&2; exit 1; }

echo "== install (keep each device unlocked until the end: iOS refuses to install on a locked one)"
failed=0
for dev in "${devices[@]}"; do
  case "$dev" in
    devicectl:*) xcrun devicectl device install app --device "${dev#*:}" "$signed" || failed=$((failed + 1)) ;;
    ios-deploy:*) ios-deploy --id "${dev#*:}" --bundle "$signed" --timeout 30 || failed=$((failed + 1)) ;;
  esac
done
echo "ios-build: Roadtrip installed on $((${#devices[@]} - failed)) of ${#devices[@]} device(s)."
if ((failed > 0)); then
  echo "« The device is locked »: unlock it, then: tools/ios-build.sh --install" >&2
  exit 1
fi
echo "First launch: Settings > General > VPN & Device Management > trust the developer."
