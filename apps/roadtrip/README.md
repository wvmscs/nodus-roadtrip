# roadtrip (the app)

NodusRetis Roadtrip: one Dioxus app with two engines, as the NodusRetis app. The web
page (served by `b2 web` of the user's node) and the Android and iOS apps, which carry their
own B2 node and use the phone's services (docs/android.md, docs/ios.md). The rules are in
[`roadtrip-core`](../../crates/roadtrip-core); here are the screens and the services of
the device. Design: [`docs/design.md`](../../docs/design.md).

Version française : [`README.fr.md`](README.fr.md).

## What it does

- **Welcome**: the app says why it needs the position (riding mode above 10 km/h,
  guidance), that the position stays on the device and goes only to the members of the
  group. Then the browser asks the user. A demo starts without the GPS.
- **Riding screen** (sound only): the mode, the speed and one big button « Where are the
  others? », which reads the guidance aloud. Nothing to read or type.
- **Stopped screen**: the offline map, the group with the guidance of each member (and how
  old the position is), « Meet here », « Hide my position », and the mode: automatic,
  riding or stopped.
- **Passenger**: keeps the stopped screen while riding.
- **Offline map**: the user chooses the region file (`.pmtiles`, layers of the Protomaps
  basemap) before leaving. The browser keeps it; the map then works without a network and
  asks nothing from a map server. No labels yet: they need fonts, which are not in the
  region file.
- **Demo**: a convoy of three riders on a synthetic route, from the last position (or
  Annecy). Each simulated rider runs the rules of `roadtrip-core` and gives its data to
  this device, as B2 carries it in the group.

- **B2 group**: when `b2 web` of the user's B2 node serves the page, the user logs in with
  the access code of `b2 web`; the Android app opens on its own node, with no code. The
  user joins the group of the ride (name and password given by the organiser) or chooses
  a channel of the node as the group. The app then
  gives its data to the group (position, « position hidden », meeting point), as the data
  of the app `org.nodusretis.roadtrip`, and receives the data of the other members. B2
  encrypts it for the members of the group. The demo shares nothing.

- **Group voice**: with a group, the rider talks to the group in push to talk (hold the
  big button, or one press of the headset button to open and one to close) or in open
  intercom (the microphone sends when the rider speaks). A short sound says that the
  microphone opens and closes. The voice of the others plays as it comes. The voice is
  B2's live voice in the group (AAC-LC 16 kHz mono, 64 ms frames, the format of the
  bitchat apps); B2 encrypts it for the members. The system chooses the audio device: the
  Bluetooth headset when one is connected; its name shows under the button.
- **Texts while riding**: a text of the group is a short sound, or is read aloud
  (setting). It waits in the messages, shown on the stopped screen; « Read the messages »
  reads the unread ones.
- **Settings** (stopped screen): push to talk or open intercom; a sound or read aloud.
  Kept on the device.

To send the voice, the browser must encode AAC (WebCodecs): Safari and Chrome on macOS,
iOS and Android do. Without it, the rider hears the others and the app says it.

- **Private exchange**: « Call » a member of the group. The member hears « … calls » and
  answers with « Answer » or the headset button. During the exchange, the voice goes to
  that member only (B2's live voice to one member, end-to-end encrypted), and the group is
  lowered (setting). « Back to the group », or the other member ending, goes back to the
  group with its own sound. A call that nobody takes ends after 30 s (setting).

- **Voice commands**: « Voice command » (button), or the « next track » button of the
  headset: a short sound, then the app listens for 5 s. « Where are the others », « read
  the messages », « private <name> », « answer », « back to the group », « silence »,
  « hide my position »; in French or in English, as the app. The recognition runs on the
  device (Vosk in WebAssembly): no sound leaves the phone. It only knows the sentences of
  the commands and the names of the group. The model of the language (about 40 MB) comes
  from the node the first time; the browser keeps it. One group per trip for now:
  « group <name> » says so. The headset button cannot be held in a browser, so the
  commands are on another button than the voice.

On Android, the phone does the work: the position (LocationManager), the voice (AudioRecord
and the AAC codec of MediaCodec), reading aloud (TextToSpeech), the voice commands (Vosk
for Android), the headset buttons (MediaSession), and a foreground service keeps the ride
going with the screen locked. The map is the same as on the web.

On iOS, Apple's frameworks do the same work, called from Rust by
[`roadtrip-ios`](../../crates/roadtrip-ios): the position (Core Location), the voice
(AVAudioEngine and the AAC codec of AVAudioConverter, Bluetooth headset through the call
profile), reading aloud (AVSpeechSynthesizer), the voice commands (the speech recognition
of the phone, on the phone only), the headset buttons (MPRemoteCommandCenter); the
background modes « audio » and « location » keep the ride going with the screen locked.

## Build and try

The app's lock file names the B2 libraries: every build goes through
`tools/with-b2.sh`, with `B2_SRC`, a nodus-retis repository that has their commit.


```sh
cargo install dioxus-cli --version 0.7.10 --locked
export B2_SRC=<a nodus-retis repository>
tools/with-b2.sh dx build --platform web --release --locked   # apps/roadtrip/target/dx/roadtrip/release/web/public
tools/with-b2.sh cargo test --locked                          # « Native group »: two nodes, through the code of the Android app
tools/android-build.sh <folder>                               # the Android APK (docs/android.md)
tools/ios-build.sh                                            # on a Mac: the iOS app, signed and installed (docs/ios.md)
```

The speech models are not in the repository: put them into the app before the build.

```sh
python3 tools/vosk-models.py     # from the repository's root; once, about 80 MB
```

With a B2 group: the user's node serves the built app with `b2 web`.

```sh
b2 web --page apps/roadtrip/target/dx/roadtrip/release/web/public
```

The browser gives the position only to a page served over HTTPS, or from `localhost`.

## Files

| File | Contents |
| --- | --- |
| `src/app.rs` | The screens |
| `src/device/` | The services of the device: clock, language, GPS, voice, storage, map; `web.rs` the browser's, `native.rs` the phone's (through JNI on Android, `roadtrip-ios` on iOS) |
| `src/group/` | The link to the B2 group; `web.rs` through the HTTP API of `b2 web`, `native.rs` the app's own node (and the test « Native group ») |
| `android/` | The Android activity with the phone's services (`MainActivity.kt`), the manifest, the shrinking rules |
| `src/demo.rs` | The simulated convoy |
| `src/texts.rs` | The texts in French and in English |
| `public/voice.js`, `public/voice-worklet.js` | The sound: microphone and AAC encoder, voice of the others, short sounds, headset button |
| `public/commands.js`, `public/vosk*` | The voice commands: speech recognition on the device (Vosk) |
| `public/map.js` | The map: MapLibre GL JS with the region file, kept in the browser |
| `public/maplibre-gl*`, `public/pmtiles.js` | Third-party scripts, see [`THIRD_PARTY.md`](../../THIRD_PARTY.md) |
