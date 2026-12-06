<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip for Android: requirements and path

French version: [`android.fr.md`](android.fr.md). Design: [`design.md`](design.md),
section 7.

## 1. Requirements

Each requirement has a check. « Two nodes » is `tests/two-nodes` with `ROADTRIP_NODE`
(the node of the app, built for a computer); « Phone » is a check on an Android phone.

| # | Requirement | Check |
| --- | --- | --- |
| A1 | The app carries its own B2 node. It needs no other app. | Phone: the app opens its page on a phone without NodusRetis. |
| A2 | The node serves the page on the loopback only, at a port chosen by the system, with a random access code of 128 bits. | Code: `node/src/lib.rs` binds `127.0.0.1:0` and uses `b2_web::random_code`. |
| A3 | The page opens without a code to type. | Two nodes: RT-01 (the page is logged in with the code of the address). |
| A4 | Two riders see each other at the right distance (± 0.1 km). | Two nodes: RT-01. |
| A5 | Group voice, private call, text read while riding, « Où sont les autres ? ». | Two nodes: RT-05 to RT-12. |
| A6 | The page has no error. | Two nodes: RT-04. |
| A7 | The node starts in less than 10 s after the first start on a phone. | Phone: time between the tap on the icon and the map. |
| A8 | When the node cannot start, the app says so in one sentence, with the cause. | Code: `MainActivity.connect`, the message « Roadtrip could not start its B2 node ». |
| A9 | The ride goes on with the screen locked (position and voice). | Phone: screen locked 5 min while riding, the other rider still sees the position. |
| A10 | The headset buttons reach the page (talk, voice command). | Phone, with a Bluetooth headset. |
| A11 | The phone's voice reads the texts while riding. | Phone. |
| A12 | One APK for phones (arm64-v8a) and emulators (x86_64). | Build: `tools/android-build.sh` copies both libraries; the APK lists `lib/arm64-v8a` and `lib/x86_64`. |

## 2. Third-party software, at fixed versions

| Software | Version | Where it is set | Reference |
| --- | --- | --- | --- |
| B2 libraries (`b2-app-node`, `b2-node`, `b2-web`) | nodus-retis commit `3ab31c52` | `node/Cargo.toml` | Same functions as `b2 run` and `b2 web --page` |
| Rust dependencies of the node | as locked | `node/Cargo.lock` (`cargo --locked`) | |
| Android NDK | 27.2.12479018 (r27c) | `tools/android-build.sh` | The NDK of the B2 apps |
| Android Gradle plugin, Kotlin | 8.7.0, 2.0.20 | `apps/roadtrip-android/build.gradle.kts` | The Android project of dioxus-cli 0.7.10, which builds the NodusRetis app |
| Gradle | 9.1.0 | `gradle/wrapper/gradle-wrapper.properties` | Same source |
| androidx webkit, appcompat, media | 1.13.0, 1.7.1, 1.7.0 | `app/build.gradle.kts` | |
| dioxus-cli (the page) | the version of `apps/roadtrip/Cargo.lock` | `tools/android-build.sh` | |
| Vosk models | small-fr-0.22, small-en-us-0.15 | `tools/vosk-models.py` | |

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

### Update

Install the new APK over the old one (`adb install -r`, or open the file). The node keeps
its folder (identity, groups); the page is copied again from the new APK at the next
start.

### End of life

Uninstall Roadtrip from the phone's settings. Android deletes the app's private storage:
the node's keys, its groups, and the page. Nothing stays on the phone.

## 4. Self-check at start

At start, the node checks that the page has `index.html`, that its folder can be written,
and that its keys open; if one fails, it stops and the app shows the cause (A8).
