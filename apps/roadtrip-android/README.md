<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# roadtrip-android (the Android app)

Roadtrip on Android phones and tablets. The app carries its own B2 node, apart from the
NodusRetis app if it is installed: each app has its own identity.

## How it works

1. At start, the app starts its node ([`node`](node), a Rust library made of the B2
   libraries) in its private storage. The node joins the Internet (Nostr relays, through
   Tor), as the B2 apps do.
2. The node serves the Roadtrip page (the folder `b2-page` of the app's assets) and the
   API of `b2 web`, on the phone's loopback, at a port chosen by the system, with an access
   code drawn at random.
3. The app shows the page in a web view, with the code in the address: no code to type.
   The page is the one of the web ([`apps/roadtrip`](../roadtrip)).

What a web view does not do alone, the app does:

- **Reading aloud**: the page's `speechSynthesis` speaks with the phone's voice
  (TextToSpeech).
- **Headset buttons**: a media session gives the page play/pause (talk, answer) and next
  or previous track (a voice command).
- **Permissions**: the position and the microphone are asked when the page needs them.
- **Screen locked**: a foreground service of type « location » keeps the ride going.

## The node

[`node`](node) has two outputs: `libroadtrip_node.so` for the app, and the program
`roadtrip-node`, the same node on a computer, which the test between two nodes uses as the
phone (`tests/two-nodes`, `ROADTRIP_NODE`). It takes the B2 libraries of nodus-retis at one
commit, written in `node/Cargo.toml`; `tools/node-cargo.sh` runs cargo on it (see
`B2_SRC` there).

## Build

```sh
tools/android-build.sh <output folder>     # from the repository's root
```

It needs the Android SDK with an NDK (`ANDROID_HOME`), a JDK 17, dioxus-cli, rustup, and a
signing key (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`). The APK
holds the node for phones (arm64-v8a) and emulators (x86_64). With
`ROADTRIP_WEB_DEBUG=1`, the page can be driven over adb (test build).

## Test

- `tests/two-nodes` with `ROADTRIP_NODE`: the node of the app, on a computer, with the
  Roadtrip page, against a `b2` node.
- `tests/android/run.sh`: two Android phones, a synthetic position each.

The workflow `Android` builds the APK (kept as the run's artifact) and, when phones are
given, runs the test on them.
