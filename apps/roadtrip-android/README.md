<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# roadtrip-android (the Android app)

Roadtrip on Android phones and tablets. The app has no B2 node of its own: it uses the
node of the NodusRetis app, so that the phone keeps one node and one identity. Without
NodusRetis, it asks to install it.

## How it works

1. Roadtrip binds to the partner service of the NodusRetis app. Android allows it only to
   an app signed with the same key (see `docs/PARTNER-APPS.md` in nodus-retis).
2. NodusRetis serves the Roadtrip page (the folder `b2-page` of this app's assets) and the
   API of `b2 web`, on the phone's loopback, with an access code drawn at random.
3. Roadtrip shows the page in a web view, with the code in the address: no code to type.
   The page is the one of the web ([`apps/roadtrip`](../roadtrip)).

What a web view does not do alone, the app does:

- **Reading aloud**: the page's `speechSynthesis` speaks with the phone's voice
  (TextToSpeech).
- **Headset buttons**: a media session gives the page play/pause (talk, answer) and next
  or previous track (a voice command).
- **Permissions**: the position and the microphone are asked when the page needs them.
- **Screen locked**: a foreground service of type « location » keeps the ride going.

## Build

```sh
tools/android-build.sh <output folder>     # from the repository's root
```

It needs the Android SDK (`ANDROID_HOME`), a JDK 17, dioxus-cli, and the signing key of the
NodusRetis app (`ROADTRIP_KEYSTORE`, `ROADTRIP_KEYSTORE_PASS`, `ROADTRIP_KEY_ALIAS`). With
`ROADTRIP_WEB_DEBUG=1`, the page can be driven over adb (test build).

## Test

`tests/android/run.sh`: two phones (emulators) with NodusRetis, a synthetic position each.
The workflow `Android` builds the APK and runs the test on the project's runner.
