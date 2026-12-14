<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Roadtrip for iOS: requirements and path

French version: [`ios.fr.md`](ios.fr.md). Design: [`design.md`](design.md), section 7.
Android: [`android.md`](android.md); this document gives only what differs.

## 0. How the app is built

The iOS app is built like the NodusRetis app on iOS (`apps/b2-app` and
`crates/b2-ios-services` in nodus-retis): the same Dioxus app as on Android,
`apps/roadtrip`, feature `mobile`, built by `dx bundle --platform ios`. The screen and the
node are the same Rust code as on Android (`src/group/native.rs`, `src/device/native.rs`);
only the phone's services change. On iOS, Apple's frameworks do the work, called from
Rust through `objc2`, as `b2-ios-services` does for NodusRetis.

| | Android | iOS |
| --- | --- | --- |
| B2 node | the app's own node, `b2_app_node::start` | the same |
| Listening | none | none |
| Map | `map.js` (MapLibre, PMTiles) in the web view, through `document::eval`; the zone downloaded in the app ([`map-download.md`](map-download.md)) | Apple's map (MapKit, `MKMapView`), online, over the map area of the web view (section 1, I16 to I19) |
| Phone's services | Roadtrip's Kotlin (`android/MainActivity.kt`), through JNI | Roadtrip's crate `crates/roadtrip-ios` (Rust, `objc2`), called directly |
| Position | `LocationManager`, provider GPS | `CLLocationManager` (Core Location) |
| Voice capture | `AudioRecord` and `MediaCodec` (AAC-LC encoder) | `AVAudioEngine` (input) and `AVAudioConverter` (AAC-LC encoder) |
| Voice playback | `MediaCodec` (decoder) and `AudioTrack` | `AVAudioConverter` (decoder) and `AVAudioPlayerNode` |
| Bluetooth headset | `AudioManager` SCO route | the audio session (`AVAudioSession`), category play and record, option Bluetooth (HFP) |
| Voice commands | Vosk, model in the APK | Apple's speech recognition on the device (`SFSpeechRecognizer`, `requiresOnDeviceRecognition`): the voice does not leave the phone, no model in the app |
| Reading aloud | `TextToSpeech` | `AVSpeechSynthesizer` |
| Headset buttons | `MediaSession` | `MPRemoteCommandCenter` (Media Player) |
| Ride with the screen locked | foreground service `RideService` | background modes `location` and `audio` |

Why not the services of `b2-ios-services`: they play the voice on the loudspeaker, like a
walkie-talkie (`play.rs`, its README), and do not route it to a Bluetooth headset; Roadtrip
needs the headset (I10). As on Android, where Roadtrip has its own Kotlin beside the
NodusRetis app's, Roadtrip has its own code for the phone's services. The voice on the air is the same as on Android and on the web (A6): AAC-LC,
16 kHz, mono, 16 kbit/s, frames of 1024 samples, from `roadtrip_core::voice::air`.

Why not Vosk: Vosk publishes no library for iOS at a fixed version. Its site lists builds
for Android, Linux, Windows and macOS; the iOS library is given by its authors on request
(the README of react-native-vosk, https://github.com/riderodd/react-native-vosk, says to
ask contact@alphacephei.com; that package carries a copy of `libvosk.xcframework` without
a version). Apple's speech recognition, on the device only, hears the voice instead.

Apple's recognition is not limited to a grammar: `contextualStrings` (the sentences of
`roadtrip_core::command::grammar`) only makes them more likely. So the transcript goes
first through `roadtrip_core::command::closest`: the sentence of the grammar nearest to
what was heard (the same similarity as `resolve`, at least 0.7), or nothing, which is the
« not understood » of Vosk's `[unk]`. Only a sentence of the grammar goes on to `parse`
and `resolve`, as on Android and on the web. When the phone cannot recognise the language
on the device, the app says that voice commands are not available; it never sends the
voice to a server.

## 1. Requirements

The requirements of Android (A1 to A15, [`android.md`](android.md) section 1) apply, with
« iPhone » for « phone ». « Native group » is the same `cargo test` on a computer.
« Apple check » is `cargo check` and `cargo clippy` of `crates/roadtrip-ios` for
`aarch64-apple-ios` on Linux, without Apple's SDK (nothing is linked). « iPhone » is a
check on an iPhone, through the Internet.

| # | Requirement | Check |
| --- | --- | --- |
| I1 | The app carries its own B2 node. It needs no other app. | iPhone: the app works without NodusRetis. |
| I2 | The app listens nowhere. | Code: as A2. |
| I3 | Web, Android and iOS riders of one group hear each other. | Code: the encoder and decoder of `roadtrip-ios` read `roadtrip_core::voice::air` (format, rate, channels, bit rate, frame, AudioSpecificConfig). iPhone with an Android phone or a web page in the same group. |
| I4 | The map shows in less than 3 s after the tap on the icon, before the node is up. | iPhone. |
| I5 | When the node cannot start, the app says so in one line, with the cause; the map stays. | Native group (as A8). |
| I6 | The node's folder is in the app's own storage (`Library/Application Support`), kept by an update, deleted by iOS at uninstall. | Code: `app_dir()` on iOS. iPhone: update, then uninstall. |
| I7 | The ride goes on with the screen locked: position and voice. | Code: `UIBackgroundModes` `location` and `audio`; `allowsBackgroundLocationUpdates`. iPhone: screen locked 5 min while riding. |
| I8 | A refused permission (position, microphone, speech recognition) gives one line that says what does not work; the rest works. iOS asks for each in the phone's language: English by default (`[ios.plist]` of `Dioxus.toml`), French from `apps/roadtrip/ios/fr.lproj/InfoPlist.strings` (Apple's mechanism, section 2). | iPhone: refuse each in turn; the questions in English, then in French. |
| I9 | The phone's voice reads the texts while riding. | iPhone. |
| I10 | The voice goes through a Bluetooth headset when one is connected (microphone and earphones); otherwise the loudspeaker. | iPhone, with a Bluetooth headset. |
| I11 | The headset buttons reach the app (talk, voice command). | iPhone, with a Bluetooth headset. |
| I12 | Voice commands are recognised on the phone only, and only the sentences of the grammar give a command. | Code: `requiresOnDeviceRecognition = true`; no recognition when `supportsOnDeviceRecognition` is false. `roadtrip-core` tests of `closest`: a sentence of the grammar said with other words around it gives the sentence; a sentence out of the grammar gives nothing. |
| I13 | The app runs on iOS 15 and later (the oldest device: an iPad on iPadOS 15). | Build: `deployment_target = "15.0"` in `Dioxus.toml`, the only place; dx 0.7.10 uses it for widgets only, so `tools/ios-build.sh` writes it as `MinimumOSVersion` into the app's `Info.plist`, checks it and prints it. Code: each Apple function used is in the table of section 2 with the first iOS version that has it, all 15 or older (from Apple's pages); `objc2` sends messages at run time, so neither the compiler nor the Apple check sees a newer call. iPad on iPadOS 15. |
| I14 | The services' code compiles for iOS without warnings. | Apple check. |
| I15 | Uninstalling leaves nothing of the rider on the phone. | iPhone (as A15): iOS deletes the app's container. |
| I16 | The map when stopped is Apple's map (MapKit, `MKMapView`), online; nothing is downloaded. Without a network, MapKit shows what it has kept, or an empty grid; the rest of the app works. Apple sees the zones shown on the map: this replaces § 6.10, points 2 and 3, of the design on iOS. MapKit does not go through Tor: with Tor on, the map is a direct link to Apple, which sees the phone's IP address. The owner accepts it: the map passes without Tor, the rest of B2 goes on through Tor. | Code: no MapLibre, no download screen on iOS. Build: `tools/ios-build.sh` checks that `otool -L` of the executable lists `MapKit.framework` (`MKMapView` is called by name), otherwise FAILED. iPhone: map with the mobile network; airplane mode: the app works. |
| I17 | The map shows what `map.js` shows, from the same `View`: the rider, the members with their name, the meeting point with its name. The first position of the rider centres the map once (20 km across); after that, the map stays where the rider moved it. | Code: one `View`, sent as JSON to `roadtrip-ios`, as to `map.js`. iPhone: demo convoy. |
| I18 | The map covers exactly the map area of the stopped screen and moves with it: page scrolled, phone turned, keyboard open, group list opened. It goes away with the stopped screen. Position: the map view is a subview of the web view's scroll view, so it scrolls with the page without a message; its frame, in the scroll view's content, is `x = rect.left + scrollX`, `y = rect.top + scrollY`, `width`, `height` (`rect` = `getBoundingClientRect()` of `#map`), with the page zoom at 1 and the content in CSS pixels = points. `adjustedContentInset` does not move the content's coordinates; it only lets the content scroll under the bars, so it is not added. The page sends the frame again on each `ResizeObserver` change and on `resize` (rotation, keyboard). | Code: the formula in one function, with a test. iPhone: the map's edges on the area's edges within 1 point (screenshot), after scrolling, after a rotation, with the keyboard open (city field of the group). |
| I19 | Apple's name and the « Legal » link of MapKit stay visible. | Code: nothing covers the bottom of the map view. iPhone. |
| I20 | A native view covers the HTML under it: on iOS, no element of the page shows over the map area. | Code: a test reads `public/style.css`: no `position: fixed` or `absolute` but in the markers of `map.js` (not used on iOS). iPhone: open each list and setting of the stopped screen. |
| I21 | `roadtrip-ios` finds the web view of dioxus: the windows of `UIApplication.connectedScenes` (iOS 13), then their views, depth first, to the first `WKWebView`. dioxus-desktop 0.7.10 builds it with wry 0.53.5 `WebViewBuilder::build(&window)` (`src/webview.rs` l. 488), and wry adds it to the window's view (`src/wkwebview/mod.rs` l. 654, `ns_view.addSubview(&webview)`). Not found (another dioxus): one line « map unavailable: web view not found », the rest works (self-check, section 4). | Code: the search in one function. iPhone. |

## 2. Third-party software, at fixed versions

The versions of Android's table that are not Android's (B2 libraries, Rust dependencies,
dioxus) apply. In addition:

| Software | Version | Where it is set | Reference |
| --- | --- | --- | --- |
| Xcode, iOS SDK | the owner's Xcode (the build writes its version) | the owner's Mac | https://developer.apple.com/documentation/xcode-release-notes |
| `objc2` and its framework crates | 0.6 / 0.3, as locked | `crates/roadtrip-ios/Cargo.toml`, `apps/roadtrip/Cargo.lock` | https://docs.rs/objc2 ; the same as `b2-ios-services` |
| `libc`, `mio` | 0.2.189, 1.2.4 (locked) | `apps/roadtrip/Cargo.lock` | `sysinfo` 0.38 (through Arti) calls `proc_pidinfo` on iOS, which `libc` 0.2.190 made macOS-only; `mio` 1.2.5 needs `libc` 0.2.190. The NodusRetis app's iOS build sets the same versions before each build (`cargo update --precise`); here the app's lock file is in the repository, so they are in it, for every target |

The Apple functions used, and the page that justifies each:

| Function | Since | Where | Reference |
| --- | --- | --- | --- |
| `[ios]` of `Dioxus.toml`: `deployment_target`, `background_modes`, `plist` (the usage texts, in English) | — | `apps/roadtrip/Dioxus.toml` | dioxus-cli 0.7.10, `src/config/manifest.rs` (`IosConfig`) |
| Usage texts in other languages: `<lang>.lproj/InfoPlist.strings` in the app, put there by `tools/ios-build.sh` (dx 0.7.10 has no setting for it) | — | `apps/roadtrip/ios/` | https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/AboutInformationPropertyListFiles.html, « Localizing Property List Values »: « you store the values for a particular localization in a strings file with the name InfoPlist.strings » |
| Position: `CLLocationManager`, `requestWhenInUseAuthorization`, `allowsBackgroundLocationUpdates`, `showsBackgroundLocationIndicator`; `NSLocationWhenInUseUsageDescription` | iOS 9 (`allowsBackgroundLocationUpdates`), 11 (`showsBackgroundLocationIndicator`), 14 (instance `authorizationStatus`) | `roadtrip-ios` | https://developer.apple.com/documentation/corelocation/handling-location-updates-in-the-background |
| Audio session: category `playAndRecord`, mode `voiceChat`, options Bluetooth HFP (bit 0x4) and `defaultToSpeaker`; `NSMicrophoneUsageDescription` | iOS 6 (category, mode `voiceChat`), 8 (option HFP) | `roadtrip-ios` | https://developer.apple.com/documentation/avfaudio/avaudiosession/categoryoptions-swift.struct/allowbluetooth ; iOS 26 renames the option `allowBluetoothHFP` and keeps the old name, deprecated; both are the bit 0x4 (`objc2-avf-audio` 0.3.2, `AVAudioSessionTypes.rs`). The code uses `AllowBluetoothHFP`: the bit sent to iOS is the same on iOS 15; clippy (`-D warnings`) refuses the deprecated name. |
| Capture: `AVAudioEngine.inputNode`, tap; AAC-LC encoder: `AVAudioConverter` to `AVAudioCompressedBuffer`, `kAudioFormatMPEG4AAC` | iOS 8 (engine), 9 (converter) | `roadtrip-ios` | https://developer.apple.com/documentation/avfaudio/avaudioconverter |
| Playback: `AVAudioConverter` (AAC to PCM), `AVAudioPlayerNode` | iOS 8 (player node), 9 (converter) | `roadtrip-ios` | https://developer.apple.com/documentation/avfaudio/avaudioplayernode |
| Background modes `audio` and `location` | iOS 4 | `Dioxus.toml` `[ios]` | https://developer.apple.com/documentation/bundleresources/information-property-list/uibackgroundmodes |
| Speech recognition on the device: `SFSpeechRecognizer`, `supportsOnDeviceRecognition`, `SFSpeechAudioBufferRecognitionRequest.requiresOnDeviceRecognition`, `contextualStrings`; `NSSpeechRecognitionUsageDescription` | iOS 10 (recogniser, `contextualStrings`), 13 (on the device) | `roadtrip-ios` | https://developer.apple.com/documentation/speech/sfspeechrecognitionrequest/requiresondevicerecognition |
| Reading aloud: `AVSpeechSynthesizer`, `AVSpeechSynthesisVoice(language:)` | iOS 7 | `roadtrip-ios` | https://developer.apple.com/documentation/avfaudio/avspeechsynthesizer |
| Headset buttons: `MPRemoteCommandCenter` (`togglePlayPauseCommand`, `nextTrackCommand`, `previousTrackCommand`) | iOS 7.1 | `roadtrip-ios` | https://developer.apple.com/documentation/mediaplayer/mpremotecommandcenter |
| App's storage, deleted at uninstall: `Library/Application Support` of the container | iOS 2 | `src/device/native.rs` | https://developer.apple.com/documentation/foundation/optimizing-your-app-s-data-for-icloud-backup ; https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/FileSystemOverview/FileSystemOverview.html |
| Map: `MKMapView`, `MKPointAnnotation` (`title`), `addAnnotations`/`removeAnnotations`, `setRegion:animated:` with `MKCoordinateRegionMakeWithDistance`; `WKWebView.scrollView` | iOS 3 (`MKMapView`, region), 4 (`MKPointAnnotation`), 8 (`WKWebView`) | `roadtrip-ios` (`objc2-map-kit` 0.3, `objc2-ui-kit` 0.3, `objc2-web-kit` 0.3) | https://developer.apple.com/documentation/mapkit/mkmapview ; https://developer.apple.com/documentation/webkit/wkwebview/scrollview |
| Development signing and installation: `codesign` with the owner's development profile; `devicectl` (iOS 17 and later), `ios-deploy` (before iOS 17) | — | `tools/ios-build.sh` | https://developer.apple.com/documentation/xcode/distributing-your-app-to-registered-devices |

## 3. Path

### Build and install (on the owner's Mac only)

Apple's SDK and the owner's signing identity are on the owner's Mac only. Nothing is built
there without the owner's agreement.

1. Once: Xcode, `rustup target add aarch64-apple-ios`, dioxus-cli of the lock file, a
   git repository of nodus-retis that has the commit of `apps/roadtrip/Cargo.toml`
   (`B2_SRC`), and a development profile for the identifier `org.nodusretis.roadtrip` (or
   a wildcard profile), with the devices in it (`ROADTRIP_IOS_PROFILE`, default
   `~/.config/b2/Roadtrip_Dev.mobileprovision`).
2. `tools/ios-build.sh --check` lists what is missing, with the fix, and builds nothing.
3. `tools/ios-build.sh` (the steps of NodusRetis's `app-ios-device.sh`) builds the app, versions it
   (`CFBundleShortVersionString` 0.1.0, `CFBundleVersion` the number of commits), signs it
   with the profile, installs it on the connected iPhones and iPads (unlocked) and launches it.

### Use

1. Open Roadtrip. The app says that it waits for its node. When stopped, Apple's map shows
   (with the mobile network).
2. iOS asks for the position, the microphone and the speech recognition when the app
   needs them. A refusal is said in one line; the rest works.
3. Join the group of the ride (name and password given by the organiser).

### Update

`tools/ios-build.sh` again: the new app replaces the old one; the container (node,
groups) stays.

### End of life

Delete Roadtrip from the home screen. iOS deletes the app's container: the node's keys,
its groups and the metrology log; MapKit's cache goes with it.

## 4. Self-check at start

As on Android (section 4 of [`android.md`](android.md)). In addition, before a voice
command, the app checks that the phone recognises the language on the device (I12); when
the stopped screen opens, it checks that it finds the web view (I21).
