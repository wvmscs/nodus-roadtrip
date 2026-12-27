<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# roadtrip-ios

The services of the iPhone for the iOS app of NodusRetis Roadtrip, through Apple's
frameworks called from Rust (objc2). The same functions as the Kotlin of the Android app;
the app's `src/device/native.rs` calls them. Requirements and versions:
[`docs/ios.md`](../../docs/ios.md).

## Features

- `location`: the position (Core Location, navigation accuracy, also in the background),
  with the permission asked when needed.
- `audio`: the audio session (microphone and Bluetooth headset through the call
  profile); the voice sent to the group (AVAudioEngine, AAC-LC 16 kHz mono by
  AVAudioConverter, frames of `roadtrip_core::voice::air`); the voice of the others (one
  player per burst, a small jitter buffer); the short sounds.
- `voice`: the language of the phone and reading aloud (AVSpeechSynthesizer).
- `speech`: the voice commands: the speech recognition of the phone, on the phone only
  (`requiresOnDeviceRecognition`), with the sentences of the grammar as hints; the app
  maps the transcript with `roadtrip_core::command::closest`.
- `headset`: the buttons of the headset (MPRemoteCommandCenter).
- `device`: the public functions and the `Events` trait by which the app receives
  positions, frames, buttons and answers. They exist on every system, so that the app is
  checked on Linux; outside iOS they answer « not available ».

Apple's objects are used on the main thread only.

## Used by

`apps/roadtrip` (feature `mobile`, iOS target).
