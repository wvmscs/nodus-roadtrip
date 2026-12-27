#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Roadtrip for iPhone and iPad (docs/ios.md), signs it with the owner's development
# profile and installs it on the connected devices: devicectl for iOS 17 and later,
# ios-deploy (Homebrew) for older ones such as an iPad on iPadOS 15. The same steps as
# NodusRetis's scripts/qualif/scenarios/app-ios-device.sh, for apps/roadtrip (feature
# `mobile`, aarch64-apple-ios) and its B2 libraries (tools/with-b2.sh). Built for iOS 15 and
# later. On the owner's Mac only (Apple's SDK licence, his signing identity), with his
# agreement.
#
#   tools/ios-build.sh --check     # prerequisites only, no build
#   tools/ios-build.sh             # build, sign, install, launch
#   tools/ios-build.sh --install   # install the last signed build again
#
# Settings, from the environment:
#   B2_SRC                 a git repository of nodus-retis (see tools/with-b2.sh)
#   ROADTRIP_IOS_PROFILE   development profile (default ~/.config/b2/Roadtrip_Dev.mobileprovision);
#                          its App ID gives the app's bundle identifier
#   ROADTRIP_IOS_IDENTITY  signing identity (default "Apple Development";
#                          `security find-identity -v -p codesigning`)
#   ROADTRIP_IOS_DEVICES   devices to install on, names or ids from `xcrun devicectl list devices`,
#                          comma-separated (default: every connected iPhone and iPad)
# The signed .app is left in apps/roadtrip/target/ios-device/.
set -euo pipefail

[[ "$(uname -s)" == Darwin ]] || { echo "ios-build runs on a Mac only" >&2; exit 1; }
root="$(git rev-parse --show-toplevel)"
PROFILE="${ROADTRIP_IOS_PROFILE:-$HOME/.config/b2/Roadtrip_Dev.mobileprovision}"
IDENTITY="${ROADTRIP_IOS_IDENTITY:-Apple Development}"
triple=aarch64-apple-ios
check_only=0
install_only=0
case "${1:-}" in
  --check) check_only=1 ;;
  --install) install_only=1 ;;
esac

work="$root/apps/roadtrip/target/ios-device"
mkdir -p "$work"
problems=0
ok() { echo "OK    $*"; }
bad() { echo "MISSING $*"; problems=$((problems + 1)); }

echo "== prerequisites"
if xcode-select -p >/dev/null 2>&1 && xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
  ok "Xcode with the iOS SDK ($(xcodebuild -version 2>/dev/null | head -n 1))"
else
  bad "Xcode with the iOS SDK: install Xcode from the App Store, open it once, then: sudo xcode-select -s /Applications/Xcode.app"
fi
if command -v rustup >/dev/null; then
  if rustup target list --installed | grep -qx "$triple"; then
    ok "Rust target $triple"
  else
    bad "Rust target $triple: rustup target add $triple"
  fi
else
  bad "rustup: https://rustup.rs"
fi
if [[ -n "${B2_SRC:-}" ]]; then
  ok "B2_SRC=$B2_SRC"
else
  bad "B2_SRC: a git repository of nodus-retis (export B2_SRC=<its folder>)"
fi
if security find-identity -v -p codesigning | grep -qF "$IDENTITY"; then
  ok "signing identity \"$IDENTITY\""
else
  bad "signing identity \"$IDENTITY\": Xcode > Settings > Accounts > Manage Certificates > + Apple Development"
fi

profile_udids=""
if [[ -f "$PROFILE" ]]; then
  security cms -D -i "$PROFILE" >"$work/profile.plist"
  appid="$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:application-identifier' "$work/profile.plist")"
  expires="$(/usr/libexec/PlistBuddy -c 'Print :ExpirationDate' "$work/profile.plist")"
  profile_udids="$(/usr/libexec/PlistBuddy -c 'Print :ProvisionedDevices' "$work/profile.plist" 2>/dev/null |
    grep -oE '[0-9A-Fa-f-]{20,}' || true)"
  ok "profile $(basename "$PROFILE"): App ID $appid, $(grep -c . <<<"$profile_udids" || true) device(s), expires $expires"
else
  appid=""
  bad "development profile $PROFILE (Apple Developer site > Profiles > + iOS App Development)"
fi

# Connected devices, looked up just before the install: a device locks itself after a
# few seconds, so looking for it before a build of several minutes is no use.
find_devices() {
  # devicectl (CoreDevice) handles iOS 17 and later; an older device
  # (e.g. an iPad on iPadOS 15) goes through ios-deploy (Homebrew), which needs no
  # Developer Mode (that mode only exists from iOS 16).
  # Each entry: "devicectl:<CoreDevice id>" or "ios-deploy:<UDID>".
  devices=()
  seen=0
  seen_udids=""
  want() { # name, id, udid: is this device among ROADTRIP_IOS_DEVICES (all when unset)?
    [[ -z "${ROADTRIP_IOS_DEVICES:-}" ]] && return 0
    tr ',' '\n' <<<"$ROADTRIP_IOS_DEVICES" | grep -qixF -e "$1" -e "$2" -e "$3"
  }
  in_profile() { # label, udid
    if [[ -n "$appid" ]] && ! grep -qixF "$2" <<<"$profile_udids"; then
      bad "$1: not in the profile (register this UDID on the Apple Developer site, then download the profile again)"
      return 1
    fi
  }
  xcrun devicectl list devices --json-output "$work/devices.json" >/dev/null 2>&1 || true
  n=0
  while id="$(plutil -extract "result.devices.$n.identifier" raw "$work/devices.json" 2>/dev/null)"; do
    name="$(plutil -extract "result.devices.$n.deviceProperties.name" raw "$work/devices.json" 2>/dev/null || echo '?')"
    udid="$(plutil -extract "result.devices.$n.hardwareProperties.udid" raw "$work/devices.json" 2>/dev/null || echo '?')"
    kind="$(plutil -extract "result.devices.$n.hardwareProperties.deviceType" raw "$work/devices.json" 2>/dev/null || echo '?')"
    os="$(plutil -extract "result.devices.$n.deviceProperties.osVersionNumber" raw "$work/devices.json" 2>/dev/null || echo 0)"
    dev_mode="$(plutil -extract "result.devices.$n.deviceProperties.developerModeStatus" raw "$work/devices.json" 2>/dev/null || echo '?')"
    pairing="$(plutil -extract "result.devices.$n.connectionProperties.pairingState" raw "$work/devices.json" 2>/dev/null || echo '?')"
    transport="$(plutil -extract "result.devices.$n.connectionProperties.transportType" raw "$work/devices.json" 2>/dev/null || true)"
    n=$((n + 1))
    case "$kind" in iPhone | iPad) ;; *) continue ;; esac
    [[ "$os" =~ ^[0-9]+ ]] || os=0
    ((${os%%.*} >= 17)) || continue # older devices: ios-deploy below
    # devicectl also lists devices paired in the past; keep only the connected ones.
    [[ -n "$transport" ]] || { echo "note  $kind \"$name\" (UDID $udid) not connected, skipped"; continue; }
    want "$name" "$id" "$udid" || continue
    seen=$((seen + 1))
    seen_udids+="$udid"$'\n'
    line="$kind \"$name\" iOS $os (UDID $udid)"
    ready=1
    [[ "$pairing" == paired ]] || { bad "$line: not paired, unlock it and answer « Trust » on the device"; ready=0; }
    [[ "$dev_mode" == enabled ]] || { bad "$line: Developer Mode is $dev_mode (Settings > Privacy & Security > Developer Mode)"; ready=0; }
    in_profile "$line" "$udid" || ready=0
    if ((ready)); then
      ok "$line"
      devices+=("devicectl:$id")
    fi
  done
  if command -v ios-deploy >/dev/null; then
    # "[....] Found <UDID> (<model>, <product>, iphoneos, arm64, <os>, <build>) a.k.a. '<name>' connected through USB."
    while IFS= read -r found; do
      udid="$(sed -E 's/.*Found ([0-9A-Fa-f-]+) .*/\1/' <<<"$found")"
      name="$(sed -nE "s/.*a\.k\.a\. '(.*)' connected.*/\1/p" <<<"$found")"
      os="$(sed -nE 's/.*iphoneos, [^,]+, ([0-9.]+),.*/\1/p' <<<"$found")"
      grep -qixF "$udid" <<<"$seen_udids" && continue
      # Only iPhones and iPads: ios-deploy also lists a paired Apple Watch.
      grep -qE '\([^,]*, (iPhone|iPad)' <<<"$found" || continue
      want "$name" "$udid" "$udid" || continue
      seen=$((seen + 1))
      line="\"$name\" iOS ${os:-?} (UDID $udid)"
      if in_profile "$line" "$udid"; then
        ok "$line, installed through ios-deploy"
        devices+=("ios-deploy:$udid")
      fi
    done < <(ios-deploy --detect --timeout 5 2>/dev/null | grep -E 'Found [0-9A-Fa-f-]+ ' || true)
  else
    echo "note  ios-deploy not installed: devices before iOS 17 (e.g. iPadOS 15) are not seen; brew install ios-deploy"
  fi
  ((seen > 0)) || bad "no device seen: connect the iPhone or iPad by cable, unlock it and answer « Trust » (devices before iOS 17 need: brew install ios-deploy)"
}

if ((problems > 0)); then
  echo "ios-build: $problems item(s) to fix"
  exit 1
fi
if ((check_only)); then
  echo "== devices"
  find_devices
  ((problems == 0)) || { echo "ios-build: $problems item(s) to fix"; exit 1; }
  echo "ios-build: everything is ready (${#devices[@]} device(s))"
  exit 0
fi

app="$work/Roadtrip.app"
if ((install_only)); then
  [[ -d "$app" ]] || { echo "no signed build in $app: run the script without --install first" >&2; exit 1; }
  bundle="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Info.plist")"
else
echo "== build"
cd "$root/apps/roadtrip"
# The oldest device (I13): deployment_target of Dioxus.toml, the only place that sets it.
IPHONEOS_DEPLOYMENT_TARGET="$(sed -n 's/^deployment_target = "\(.*\)"$/\1/p' Dioxus.toml)"
[[ -n "$IPHONEOS_DEPLOYMENT_TARGET" ]] || { echo "no deployment_target in Dioxus.toml" >&2; exit 1; }
export IPHONEOS_DEPLOYMENT_TARGET
# Cargo.lock already keeps libc 0.2.189 and mio 1.2.4 (docs/ios.md, section 2), as
# app-ios-device.sh does with cargo update --precise.
ver="$(awk '/^name = "dioxus"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
if ! dx --version 2>/dev/null | grep -qF "$ver"; then
  if command -v cargo-binstall >/dev/null; then
    cargo binstall -y --force "dioxus-cli@$ver"
  else
    cargo install --locked --force dioxus-cli --version "$ver"
  fi
fi
rm -rf target/dx
"$root/tools/with-b2.sh" dx build --platform ios --release --target "$triple" --locked
built="$(find target/dx -name '*.app' -maxdepth 8 -type d | head -n 1)"
[[ -n "$built" ]] || { echo "no .app under target/dx" >&2; find target/dx -maxdepth 6 | head -n 50; exit 1; }
rm -rf "$app"
ditto "$built" "$app"
# Apple's map (docs/ios.md, I16): MKMapView is called by name, so check that the
# executable links MapKit (as scripts/qualif/siri-intents.sh of NodusRetis checks App Intents).
exe="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Info.plist")"
if ! otool -L "$app/$exe" | grep -q 'MapKit.framework'; then
  echo "FAILED: MapKit is not linked in $app/$exe: no Apple map" >&2
  exit 1
fi

echo "== sign"
cp "$PROFILE" "$app/embedded.mobileprovision"
/usr/libexec/PlistBuddy -x -c 'Print :Entitlements' "$work/profile.plist" >"$work/entitlements.plist"
bundle="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Info.plist")"
# An explicit profile is for one bundle identifier: give the app that identifier.
# A wildcard profile keeps the app's own.
case "$appid" in
  *.\*) ;;
  *)
    bundle="${appid#*.}"
    /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $bundle" "$app/Info.plist"
    ;;
esac
# Sets a key to a string, whether Info.plist has it already or not (as
# scripts/qualif/apple-info-plist.sh of NodusRetis).
plist_string() { # plist key value
  /usr/libexec/PlistBuddy -c "Set :$2 $3" "$1" 2>/dev/null ||
    /usr/libexec/PlistBuddy -c "Add :$2 string $3" "$1"
}
plist_string "$app/Info.plist" MinimumOSVersion "$IPHONEOS_DEPLOYMENT_TARGET"
plist_string "$app/Info.plist" CFBundleDisplayName Roadtrip
# The version shown (docs/ios.md, path step 3): the app's version and the number of commits.
plist_string "$app/Info.plist" CFBundleShortVersionString "$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
plist_string "$app/Info.plist" CFBundleVersion "$(git rev-list --count HEAD)"
# The texts of iOS's questions in each language (I8): ios/<lang>.lproj/InfoPlist.strings.
for strings in ios/*.lproj/InfoPlist.strings; do
  lproj="$(basename "$(dirname "$strings")")"
  mkdir -p "$app/$lproj"
  cp "$strings" "$app/$lproj/InfoPlist.strings"
done
# Nested code first, then the app: dyld refuses an unsigned dylib at launch.
find "$app" -mindepth 1 \( -name '*.dylib' -o -name '*.framework' \) -prune -print |
  while IFS= read -r nested; do
    codesign --force --sign "$IDENTITY" "$nested"
  done
codesign --force --sign "$IDENTITY" --entitlements "$work/entitlements.plist" "$app"
codesign --verify --strict "$app"
echo "signed: $app ($bundle)"
fi

echo "== devices"
if [[ -t 0 ]]; then
  read -r -p "Connect and unlock the iPhone and the iPad, then press Enter: " _
fi
find_devices
if ((problems > 0)); then
  echo "ios-build: $problems item(s) to fix, then: $0 --install"
  exit 1
fi
((${#devices[@]} > 0)) || { echo "ios-build: no device to install on, then: $0 --install" >&2; exit 1; }

echo "== install"
# Each device on its own: a locked device must not stop the others.
next_steps="launch it from the home screen (first launch: Settings > General > VPN & Device Management > trust the developer)"
failed=0
for dev in "${devices[@]}"; do
  case "$dev" in
    devicectl:*)
      if xcrun devicectl device install app --device "${dev#*:}" "$app"; then
        xcrun devicectl device process launch --device "${dev#*:}" "$bundle" ||
          echo "installed on ${dev#*:}; $next_steps"
      else
        echo "FAILED on ${dev#*:}: unlock the device, keep it unlocked, then: $0 --install"
        failed=$((failed + 1))
      fi
      ;;
    ios-deploy:*)
      # Install only: launching through ios-deploy needs a debugger image for the device's
      # iOS version, which recent Xcode no longer ships for iOS 15.
      if ios-deploy --id "${dev#*:}" --bundle "$app" --timeout 30; then
        echo "installed on ${dev#*:}; $next_steps"
      else
        echo "FAILED on ${dev#*:}: unlock the device, keep it unlocked, then: $0 --install"
        failed=$((failed + 1))
      fi
      ;;
  esac
done
echo "ios-build: Roadtrip installed on $((${#devices[@]} - failed)) of ${#devices[@]} device(s)"
((failed == 0))
