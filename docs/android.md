<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip for Android: requirements and path

> Draft for review: section 0 and the requirements describe the native app; sections 2
> and 3 still describe the first version (web view and local page) and change with the
> code.

French version: [`android.fr.md`](android.fr.md). Design: [`design.md`](design.md),
section 7.

## 0. How the app is built

The Android app is built like the NodusRetis app (`apps/b2-app` in nodus-retis): one Dioxus
app, `apps/roadtrip`, with two engines.

| | Web page | Android app |
| --- | --- | --- |
| Build | `dx bundle --platform web` (wasm) | `dx bundle --platform android`, feature `mobile`: the screen is native Rust, in the app's process; the web view only shows it (Dioxus) |
| B2 node | the node of `b2 web`, through its HTTP API (`src/group/web.rs`) | the app's own node, `b2_app_node::start`, called directly (`src/group/native.rs`, the trait `Network` of `b2-app-core`, as the NodusRetis app) |
| Listening | `b2 web` | **none**: no port, no socket; the screen and the node are in one process |
| Map (`map.js`, MapLibre, PMTiles) | called from wasm | the same files, in the web view, called by the native screen through `document::eval` |
| Position | the browser's geolocation | Android's location (`LocationManager`, GPS), through JNI, in `android/MainActivity.kt` |
| Voice capture and playback (AAC, 16 kHz) | WebCodecs in the page (`voice.js`) | Android's microphone and codecs (`AudioRecord`, `MediaCodec`, `AudioTrack`), through JNI, as the NodusRetis app does (`B2Live`) |
| Voice commands (Vosk, local model) | Vosk in a web worker (`commands.js`) | the same Vosk models, run by the Vosk library for Android (`com.alphacephei:vosk-android`, version to fix in section 2 before any code), fed with the samples of the Android microphone |
| Reading aloud | `speechSynthesis` | Android's `TextToSpeech`, through JNI, as the NodusRetis app does (`B2System`) |
| Headset buttons | Media Session of the page | Android's `MediaSession`, in `android/MainActivity.kt` |
| Ride with the screen locked | — | foreground service `RideService`, types `location` and `microphone` |

The Kotlin code is Roadtrip's own, in `apps/roadtrip/android/` (given to dx by
`Dioxus.toml`, as the NodusRetis app does); it follows the NodusRetis app's choices without
copying its code. The Kotlin shell `apps/roadtrip-android` and the program `roadtrip-node` go
away: dx builds the whole APK.

## 1. Requirements

Each requirement has a check. « Native group » is `cargo test` of `src/group/native.rs`
on a computer: two nodes in one process, joined by the direct transport, through the same
code as the app. « Two nodes » is `tests/two-nodes` (web page). « Phone » is a check on an
Android phone.

| # | Requirement | Check |
| --- | --- | --- |
| A1 | The app carries its own B2 node. It needs no other app. | Phone: the app opens its map on a phone without NodusRetis. |
| A2 | The Android app listens nowhere: the screen calls the node in its own process. | Code: no `b2-web` and no listening in the Android build; `b2_app_node::start` with `listen: None` and no `connect`. |
| A3 | The app opens without a code to type. | Native group: the screen gets the user (`me`) without a login. |
| A4 | Two riders see each other at the right distance (± 0.1 km). | Native group: positions sent by one node reach the other; distance by `roadtrip-core` (its tests). Two nodes: RT-01. |
| A5 | Group voice, private call, text read while riding, « Où sont les autres ? ». | Native group: voice frames, call signals and texts go from one node to the other. Two nodes: RT-05 to RT-12 for the screen's logic. Phone: the four functions. |
| A6 | The screen has no error. | Two nodes: RT-04; phone. |
| A7 | The node starts in less than 10 s after the first start on a phone. | Phone: time between the tap on the icon and the map. |
| A8 | When the node cannot start, the app says so in one sentence, with the cause. | Native group: a node folder that cannot be written gives the message « Roadtrip could not start its B2 node: <cause> ». |
| A9 | The ride goes on with the screen locked (position and voice). | Phone: screen locked 5 min while riding, the other rider still sees the position and hears the voice. |
| A10 | The headset buttons reach the page (talk, voice command). | Phone, with a Bluetooth headset. |
| A11 | The phone's voice reads the texts while riding. | Phone. |
| A12 | One APK for phones (arm64-v8a) and emulators (x86_64). | Build: the APK lists `lib/arm64-v8a` and `lib/x86_64` (`unzip -l`, in `tools/android-build.sh`). |
| A13 | An update keeps the node's identity and groups. | Native group: a node started again on its folder has the same identity and groups. Android keeps the app's storage on an update signed with the same key (reference below). |

## 2. Third-party software, at fixed versions

| Software | Version | Where it is set | Reference |
| --- | --- | --- | --- |
| B2 libraries (`b2-app-node`, `b2-node`, `b2-web`) | nodus-retis commit `3ab31c52` | `node/Cargo.toml` | The same functions as `b2 run` and `b2 web --page` |
| Rust dependencies of the node | as locked | `node/Cargo.lock` (`cargo --locked`) | |
| Rust targets `aarch64-linux-android`, `x86_64-linux-android` | the Rust of the machine (1.92 or later) | `tools/android-build.sh` | https://doc.rust-lang.org/rustc/platform-support/android.html |
| Android NDK | 27.2.12479018 (r27c) | `tools/android-build.sh` | https://developer.android.com/ndk/downloads/revision_history ; the NDK of the B2 apps |
| Android Gradle plugin | 8.7.0 | `apps/roadtrip-android/build.gradle.kts` | https://developer.android.com/build/releases/past-releases/agp-8-7-0-release-notes : Gradle 8.9 or later, JDK 17, API level 35 at most |
| Kotlin Gradle plugin | 2.0.20 | same file | |
| Gradle | 9.1.0 | `gradle/wrapper/gradle-wrapper.properties` | Above the minimum of the plugin (8.9); the same three versions as the Android project of dioxus-cli 0.7.10, which builds the NodusRetis app |
| androidx webkit, appcompat, media | 1.13.0, 1.7.1, 1.7.0 | `app/build.gradle.kts` | Below |
| dioxus-cli (the page) | the version of `apps/roadtrip/Cargo.lock` | `tools/android-build.sh` | |
| Vosk models | small-fr-0.22, small-en-us-0.15 | `tools/vosk-models.py` | |

The options used, and the page that justifies each:

| Option | Where | Reference |
| --- | --- | --- |
| `minSdk 26`, `targetSdk 34` | `app/build.gradle.kts` | https://developer.android.com/guide/topics/manifest/uses-sdk-element ; 34 is below the maximum of the plugin (35) |
| Foreground service of types `location` and `microphone`, permissions `FOREGROUND_SERVICE_LOCATION` and `FOREGROUND_SERVICE_MICROPHONE`, started only after the runtime permission (A9) | `AndroidManifest.xml`, `RideService.kt` | https://developer.android.com/develop/background-work/services/fgs/service-types |
| Runtime permissions of the position and the microphone, asked when the page needs them | `MainActivity.kt` | https://developer.android.com/training/permissions/requesting ; https://developer.android.com/reference/android/webkit/WebChromeClient |
| Script before the page's scripts (`WebViewCompat.addDocumentStartJavaScript`, feature `DOCUMENT_START_SCRIPT`) | `MainActivity.kt` | https://developer.android.com/reference/androidx/webkit/WebViewCompat |
| Media session for the headset buttons (A10) | `MainActivity.kt` | https://developer.android.com/media/legacy/media-buttons |
| Reading aloud (`TextToSpeech`, query `TTS_SERVICE`) (A11) | `MainActivity.kt`, `AndroidManifest.xml` | https://developer.android.com/reference/android/speech/tts/TextToSpeech ; https://developer.android.com/training/package-visibility |
| `usesCleartextTraffic`: the page is on the loopback, in HTTP | `AndroidManifest.xml` | https://developer.android.com/guide/topics/manifest/application-element#usesCleartextTraffic |
| `versionCode` that grows with each version, same signing key for an update (A13) | `tools/android-build.sh` | https://developer.android.com/studio/publish/versioning ; https://developer.android.com/studio/publish/app-signing |

## 3. Path

### Build

1. A machine with: the Android SDK (`ANDROID_HOME`) with the NDK 27.2.12479018, a JDK 17
   (`JAVA_HOME`), rustup, dioxus-cli, a git repository of nodus-retis that has the commit
   of `node/Cargo.toml` (`B2_SRC`), and a signing key (`ROADTRIP_KEYSTORE`,
   `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`).
2. `tools/android-build.sh <folder>` gives `<folder>/roadtrip.apk`, named
   « 0.1.0 <commit> (built <date>) ».

### Install

1. Copy `roadtrip.apk` to the phone and open it, or `adb install -r roadtrip.apk`.
2. Android asks to allow the installation of the app: accept.

### Use

1. Open Roadtrip. At the first start, the node makes its keys; the map opens.
2. Android asks for the position, then the microphone, when the page needs them.
3. Join the group of the ride (name and password given by the organiser).

### Signing key and version number

- Android installs an update over an installed app only when both are signed with the
  same key, and when the new `versionCode` is greater.
- The `versionCode` is the number of commits of the history (`git rev-list --count
  HEAD`): it grows with each commit of `main`. No counter is kept anywhere.
- Test builds (the artifact of the workflow) are signed with the test key of the build
  machine, given in its environment (`ROADTRIP_KEYSTORE`); a phone that has a test build
  takes only test builds as updates.
- A published version is signed by the publisher, with the publisher's key, which the publisher
  keeps and saves. That key is never on a build machine.

### Update

Install the new APK over the old one (`adb install -r`, or open the file), with the same
key. The node keeps its folder (identity, groups); the page is copied again from the new
APK at the next start.

### End of life

Uninstall Roadtrip from the phone's settings. Android deletes the app's private storage:
the node's keys, its groups, and the page. Nothing stays on the phone.

## 4. Self-check at start

At start, the node checks that the page has `index.html`, that its folder can be written,
and that its keys open; if one fails, it stops and the app shows the cause (A8).
