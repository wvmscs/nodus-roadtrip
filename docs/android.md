<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip for Android: requirements and path

French version: [`android.fr.md`](android.fr.md). Design: [`design.md`](design.md),
section 7.

## 0. How the app is built

The Android app is built like the NodusRetis app (`apps/b2-app` in nodus-retis): one Dioxus
app, `apps/roadtrip`, with two engines.

| | Web page | Android app |
| --- | --- | --- |
| Build | `dx bundle --platform web` (wasm) | `dx bundle --platform android`, feature `mobile`: the screen is native Rust, in the app's process; the web view only shows it (Dioxus) |
| B2 node | the node of `b2 web`, through its HTTP API (`src/group/web.rs`) | the app's own node, `b2_app_node::start`, called directly (`src/group/native.rs`, through the trait `Network` of `b2-app-core`, as the NodusRetis app) |
| Listening | `b2 web` | **none**: no port, no socket; the screen and the node are in one process |
| Map (`map.js`, MapLibre, PMTiles) | called from wasm | the same files, in the web view, called by the native screen through `document::eval` |
| Position | the browser's geolocation | Android's location (`LocationManager`, provider GPS), in `android/MainActivity.kt`, through JNI |
| Voice capture and playback | WebCodecs in the page (`voice.js`) | Android's `AudioRecord`, `MediaCodec` and `AudioTrack`, in `android/MainActivity.kt`, through JNI |
| Voice commands (Vosk, local model) | Vosk in a web worker (`commands.js`, vosk-browser) | the Vosk library for Android, fed with the samples of the Android microphone |
| Reading aloud | `speechSynthesis` | Android's `TextToSpeech`, through JNI |
| Headset buttons | Media Session of the page | Android's `MediaSession` |
| Ride with the screen locked | — | foreground service `RideService`, types `location` and `microphone` |

The Kotlin code is Roadtrip's own, in `apps/roadtrip/android/` (given to dx by
`Dioxus.toml`, as the NodusRetis app does). It follows the NodusRetis app's choices
(`B2System`, `B2Live`) without copying its code. dx builds the whole APK.

### The voice commands' models

The Vosk library for Android reads a model from a folder: the model of the phone's
language is copied once from the APK's assets into the app's own external storage
(`getExternalFilesDir`, where `StorageService.unpack` writes), at the first use of a voice
command, and again only after an update. Android removes the app's own storage, internal
and external, when the app is uninstalled (A15;
https://developer.android.com/training/data-storage/app-specific).
It takes about 50 MB of storage per language and some seconds, in the background: the
map shows before (A7), and a voice command said meanwhile gets the earcon « not ready ».
The APK with both models weighs about 117 MB (models 83 MB, libraries for arm64-v8a and x86_64, page); the build
writes its size.

### The voice on the air

Web and Android riders of one group hear each other: both send the same frames.

| | Value | Web | Android |
| --- | --- | --- | --- |
| Codec | AAC-LC | `mp4a.40.2` (WebCodecs) | `audio/mp4a-latm`, `KEY_AAC_PROFILE = AACObjectLC` |
| Sampling | 16 kHz, mono | `sampleRate: 16000, numberOfChannels: 1` | `KEY_SAMPLE_RATE 16000`, `KEY_CHANNEL_COUNT 1` |
| Bit rate | 16 kbit/s | `bitrate: 16000` | `KEY_BIT_RATE 16000` |
| Frame | 1024 samples (64 ms), raw AAC (no ADTS) | one `EncodedAudioChunk` | one output buffer of the encoder |
| Decoder set-up | the AudioSpecificConfig of AAC-LC 16 kHz mono | `description` | `csd-0` |

## 1. Requirements

Each requirement has a check.

- « Native group » is `cargo test` of `src/group/native.rs` on a computer: two nodes in
  one test process, through the same code as the app. The two test nodes are joined by
  the direct transport on the loopback: only the test listens; the app never does (A2).
- « Two nodes » is `tests/two-nodes`: two `b2` nodes on a computer and the web page.
- « Phone » is a check on Android phones, through the Internet (Nostr relays, through
  Tor): the only check of the real path between phones.

| # | Requirement | Check |
| --- | --- | --- |
| A1 | The app carries its own B2 node. It needs no other app. | Phone: the app works on a phone without NodusRetis. |
| A2 | The app listens nowhere: the screen calls the node in its own process. | Code: no `b2-web` in the Android build; `b2_app_node::start` with `listen: None` and an empty `connect`. |
| A3 | The app opens without a code to type. | Native group: the screen gets the user (`me`) without a login. |
| A4 | Two riders see each other at the right distance (± 0.1 km). | Native group: a position sent by one node reaches the other. `roadtrip-core` tests: the distance. Phone. |
| A5 | Group voice, private call, text read while riding, « Où sont les autres ? ». | Native group: voice frames, call signals and texts go from one node to the other. Two nodes: RT-05 to RT-12 (the screen's logic, shared). Phone. |
| A6 | Web and Android riders of one group hear each other. | Code: the settings of the table « The voice on the air » are one set of constants in `roadtrip-core`, read by `voice.js` and by `MainActivity.kt`; a `roadtrip-core` test checks the AudioSpecificConfig against them. Phone with a web page in the same group. |
| A7 | The map shows in less than 3 s after the tap on the icon, before the node is up. While the node starts (keys, Tor), the app says that it waits for it. | Phone: time to the map; the waiting line shows until the node answers. |
| A8 | When the node cannot start, the open app says so in one line, with the cause; the map stays. | Native group: a node folder that cannot be written gives the line « Roadtrip could not start its B2 node: <cause> ». |
| A9 | The ride goes on with the screen locked (position and voice). | Phone: screen locked 5 min while riding; the other rider still sees the position and hears the voice. |
| A10 | The headset buttons reach the app (talk, voice command). | Phone, with a Bluetooth headset. |
| A11 | The phone's voice reads the texts while riding. | Phone. |
| A12 | One APK for phones (arm64-v8a) and emulators (x86_64), loadable on phones with 16 KB pages. | Build: the Rust library is linked with `-z max-page-size=16384` (the NDK r27 does not align on 16 KB by default; r28 does). The Gradle project keeps only these two ABIs (`ndk.abiFilters`). `tools/android-build.sh` then lists `lib/arm64-v8a` and `lib/x86_64` in the APK, refuses any other ABI in it, checks that each `.so` has LOAD segments aligned on 16 KB (`readelf -l`), and that the APK keeps them aligned on 16 KB (`zipalign -c -P 16 -v 4`). |
| A13 | An update keeps the node's identity and groups. | Native group: a node started again on its folder has the same identity and groups. Android keeps the app's storage on an update signed with the same key (section 2). |
| A14 | A refused permission (position or microphone) gives one line that says what does not work; the rest works. | Phone: refuse each permission in turn. |
| A15 | Uninstalling leaves nothing of the rider on the phone: identity, groups, map regions, metrology log. | Phone: after uninstalling, the app's folders are gone (Android deletes the app's private storage; section 2). Code: nothing is written outside the app's private storage. |

## 2. Third-party software, at fixed versions

| Software | Version | Where it is set | Reference |
| --- | --- | --- | --- |
| B2 libraries (`b2-app-node`, `b2-app-core`) | nodus-retis commit `3ab31c52` | `apps/roadtrip/Cargo.toml` (git, `rev`) | The same functions as the NodusRetis app (`own_node`, trait `Network`) |
| Rust dependencies | as locked | `apps/roadtrip/Cargo.lock` (`--locked`) | |
| dioxus, dioxus-cli | 0.7.10 (the lock file); dx 0.7.10 | `apps/roadtrip/Cargo.lock`, `tools/android-build.sh` (checks dx of the lock file's version) | https://dioxuslabs.com/learn/0.7/ |
| Android project of dx (Android Gradle plugin, Kotlin, Gradle) | 8.7.0, 2.0.20, 9.1.0 | made by dioxus-cli 0.7.10 | https://developer.android.com/build/releases/past-releases/agp-8-7-0-release-notes : Gradle 8.9 or later, JDK 17, API level 35 at most |
| Android build-tools (zipalign, apksigner) | 35.0.0 (first with `zipalign -P`) | `tools/android-build.sh` (installed by the SDK's sdkmanager if missing) | https://developer.android.com/tools/releases/build-tools |
| Android NDK | 27.2.12479018 (r27c) | `tools/android-build.sh` | https://developer.android.com/ndk/downloads/revision_history |
| Vosk for Android | `com.alphacephei:vosk-android` 0.3.75, with JNA 5.18.1 (Apache-2.0) | `android/` Gradle dependency | https://alphacephei.com/vosk/android ; its `.so` files are aligned on 16 KB (A12) |
| Vosk models | small-fr-0.22 (zip 42 MB), small-en-us-0.15 (zip 41 MB), from https://alphacephei.com/vosk/models | `tools/vosk-models.py`, with the SHA-256 of each zip, checked at each use | The same model files as the web; the web gets them as `.tar.gz` (vosk-browser), Android in the APK's assets |

The Android functions used, and the page that justifies each:

| Function | Where | Reference |
| --- | --- | --- |
| `minSdk 26`, `targetSdk 34` | `Dioxus.toml` / dx | https://developer.android.com/guide/topics/manifest/uses-sdk-element |
| Foreground service of types `location` and `microphone`; permissions `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `FOREGROUND_SERVICE_MICROPHONE` (needed from Android 14); started only once the runtime permission is granted (A9) | `android/AndroidManifest.xml`, `RideService` | https://developer.android.com/develop/background-work/services/fgs/service-types |
| Runtime permissions `ACCESS_FINE_LOCATION`, `RECORD_AUDIO`, `POST_NOTIFICATIONS`; a refusal is kept and said (A14) | `android/MainActivity.kt` | https://developer.android.com/training/permissions/requesting |
| Position: `LocationManager.requestLocationUpdates`, provider `GPS_PROVIDER` | `android/MainActivity.kt` | https://developer.android.com/reference/android/location/LocationManager |
| Capture: `AudioRecord`, 16 kHz, mono, PCM 16 bits | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/AudioRecord |
| AAC-LC encoder and decoder: `MediaCodec`, `audio/mp4a-latm`, `KEY_AAC_PROFILE`, `csd-0` | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/MediaCodec ; https://developer.android.com/reference/android/media/MediaFormat#KEY_AAC_PROFILE ; https://developer.android.com/media/platform/supported-formats (AAC LC, encoder and decoder) |
| Playback: `AudioTrack`, 16 kHz, mono | `android/MainActivity.kt` | https://developer.android.com/reference/android/media/AudioTrack |
| Vosk: `Model`, `Recognizer` with a grammar, `acceptWaveForm` | `android/MainActivity.kt` | https://alphacephei.com/vosk/android ; https://github.com/alphacep/vosk-api/tree/master/android |
| Reading aloud: `TextToSpeech`, query `TTS_SERVICE` | `android/MainActivity.kt`, manifest | https://developer.android.com/reference/android/speech/tts/TextToSpeech ; https://developer.android.com/training/package-visibility |
| Headset buttons: `MediaSession` | `android/MainActivity.kt` | https://developer.android.com/media/legacy/media-buttons |
| `versionCode` that grows with each version; same signing key for an update (A13) | `tools/android-build.sh` | https://developer.android.com/studio/publish/versioning ; https://developer.android.com/studio/publish/app-signing |
| Private storage deleted at uninstall (A15) | — | https://developer.android.com/training/data-storage/app-specific |
| Only the ABIs arm64-v8a and x86_64 (A12) | `tools/android-build.sh` (`ndk { abiFilters }` in the Gradle project) | https://developer.android.com/ndk/guides/abis#gc |
| Pages of 16 KB (A12) | `tools/android-build.sh` | https://developer.android.com/guide/practices/page-sizes |

## 3. Path

### Build

1. A machine with: the Android SDK (`ANDROID_HOME`) with the NDK 27.2.12479018, a JDK 17
   (`JAVA_HOME`), rustup, dioxus-cli of the lock file, a git repository of nodus-retis
   that has the commit of `apps/roadtrip/Cargo.toml` (`B2_SRC`), and a signing key
   (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`).
2. `tools/android-build.sh <folder>` gives `<folder>/roadtrip.apk`, named
   « 0.1.0 <commit> (built <date>) », after the checks of A12. It runs dx through
   `tools/with-b2.sh`, which gives the B2 libraries of `B2_SRC` to the build.
3. `tools/with-b2.sh cargo test --locked` is the check « Native group ».

### Install

1. Copy `roadtrip.apk` to the phone and open it, or `adb install -r roadtrip.apk`.
2. Android asks to allow the installation of the app: accept.

### Use

1. Open Roadtrip. The map shows; at the first start, the node makes its keys, and the app
   says that it waits for the node until it answers.
2. Android asks for the position, then the microphone, when the app needs them. A refusal
   is said in one line; the rest works.
3. Join the group of the ride (name and password given by the organiser).

### Signing key and version number

- Android installs an update over an installed app only when both are signed with the
  same key, and when the new `versionCode` is greater.
- The `versionCode` is the number of commits of the history (`git rev-list --count
  HEAD`): it grows with each commit of `main`. No counter is kept anywhere.
- Test builds (the artifact of the workflow) are signed with the test key of the build
  machine, given in its environment (`ROADTRIP_KEYSTORE`); a phone that has a test build
  takes only test builds as updates.
- A build of a branch may have a smaller `versionCode` than the version installed:
  Android then refuses to install it over. The test installs a branch build after
  uninstalling the app (`adb uninstall org.nodusretis.roadtrip`, which deletes the test
  node); a rider installs only builds of `main`.
- A published version is signed by the publisher, with the publisher's key, which the
  publisher keeps and saves. That key is never on a build machine.

### Update

Install the new APK over the old one (`adb install -r`, or open the file), with the same
key. The node keeps its folder (identity, groups).

### End of life

Uninstall Roadtrip from the phone's settings. Android deletes the app's private storage:
the node's keys, its groups, the map regions and the metrology log. Nothing stays on the
phone.

## 4. Self-check at start

At start, the app shows the map at once, then starts the node: it checks that its folder
can be written and that its keys open. If one fails, the app keeps the map and says the
cause in one line (A8). It checks each permission before using the function, and says a
refusal in one line (A14).
