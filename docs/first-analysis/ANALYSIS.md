<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Motorcycle roadtrip demo: analysis

1 November 2026, on B2 as it was that day. Specification: [`README.md`](README.md). French
original: [`ANALYSIS.fr.md`](ANALYSIS.fr.md).

The demo is feasible in v0 with smartphones, without the ESP32 box: about half of the
building blocks already exist (encrypted group, BLE mesh, Internet through Nostr, gateways);
what is mostly missing is media, history for absent friends, and the mobile app itself.

Analysis done by reading the code, without testing on hardware. Nothing is coded: each gap
comes with a "now" or "postpone + simulation" proposal, to be decided case by case.

Three findings change how the specification reads:

- **The group's "public key" cannot be enough to read the group.** A key that gives access
  to the exchanges is a shared secret. In v0, the group is represented by a ticket (public
  identifier + group secret), and B2 can almost do this already with a protected channel
  whose password is drawn at random.
- **Between motorcycles, mobile Internet (4G/5G) will be the main link and BLE the fallback.**
  BLE 4.x range between motorcycles 50 to 200 m apart is uncertain (assumption to be
  measured); the BLE mesh serves when stopped and in dead zones.
- **The ESP32-S3 and C6 boards cannot pair with a helmet**: they have no Bluetooth Classic
  (the HFP/A2DP profiles helmets use). The voice box is postponed, simulated by a Raspberry
  Pi, which does have Bluetooth Classic.

For the owner to decide: the eight decisions D1 to D8 in the last section.

## What B2 can do today

The core covers transport and security for a text group; it carries neither images nor
sound, and does not keep a channel's history.

| Building block | State on `main` | Useful to the demo for |
| --- | --- | --- |
| Channels (`b2-node`) | Public, or password-protected (Argon2id key, ChaCha20-Poly1305). Channel ownership goes to the first claimant (TOFU). | The roadtrip group |
| Channel message payload (`b2-proto`) | `ChannelBody::Plain(String)` or `Encrypted(Vec<u8>)`: text only. Packets up to 64 KiB, fragmented per link. | Text; base for media |
| Mesh (`b2-mesh`) | Flooding with TTL 7, dedup, 20 packets/s per sender (burst 60). Store-and-forward only for **addressed** packets (512, 12 h): a channel message is not kept. | Relaying between motorcycles |
| BLE (`b2-transport-ble`, mobile POCs) | Code written, never tried on hardware; known defects of the BLE transport. | Local link between riders |
| Nostr (`b2-transport-nostr`) | **Ephemeral** events (the relay stores nothing), 16 KiB max frame, Tor possible. | Remote friends, riders on 4G |
| Matrix / Discord gateways (`b2-bridge`) | Relay a channel, protected ones included if listed; text truncated to 2000 characters. Discord tried for real. | Friends without the B2 app |
| Storage (`b2-store`) | SQLCipher, messages, contacts, channels; panic. No attachments. | Messages received on the road |
| Interfaces | Full `b2` CLI; `b2-ffi` (Swift/Kotlin): join, send, read a channel, JSON events. iOS POC never built in Xcode, Android POC not tried. | The riders' app |
| ESP32 (`firmware/b2-esp32`) | Mesh relay with no identity or key, or USB radio; BLE peripheral only; never flashed. | Relaying only, not voice |

Sources (in B2's repository, nodus-retis): `docs/ARCHITECTURE.md`, the crates' READMEs,
`crates/b2-proto/src/payload.rs`, `crates/b2-mesh/src/router.rs`, the architecture document
v2 (`docs/architecture-phase1-v2.md`) and a BLE study made on a test bench.

## Need by need

Of 14 needs, only one is already covered (B9), 10 are proposed for v0 and 3 are to be
postponed with a simulation. "Now" and "postpone" are proposals.

| # | Need (spec) | What exists | What is missing | Proposal |
| --- | --- | --- | --- | --- |
| B1 | Ad hoc group, joined with its key | Password-protected, encrypted channel | A group "ticket" (public id + random 32-byte secret) as text or QR; channel name derived from the id; ownership proven by the creator's key instead of TOFU | **Now** (small) |
| B2 | Text when stopped | Channel messages, CLI, FFI | The app screen | **Now** (with the app, B14) |
| B3 | Images when stopped | Nothing: the payload is text | A "media" content type split into chunks, hashed, reassembled and stored; compression in the app (about 50 KiB per image) | **Now**, Internet first, size capped on BLE |
| B4 | Voice while riding: voice messages ("delayed walkie-talkie") | Nothing | Recording through the helmet microphone, Opus encoding at 8 to 12 kbit/s, sent as media (B3), automatic playback on the road | **Now**, after B3 |
| B5 | Voice while riding: live intercom | Nothing | Real-time stream, jitter, priority on the mesh, duplex | **Postpone**; simulate latency and losses in `b2-transport-sim` |
| B6 | Images received on the road kept for the stop | Encrypted message storage | Attachments in `b2-store`; "to view when stopped" queue in the app | **Now** (comes with B3 and B8) |
| B7 | Text received on the road: beep or TTS read-out | Node events to the app | Native beep and TTS (AVSpeechSynthesizer, Android TextToSpeech) on the helmet's Bluetooth output | **Now**, in the app |
| B8 | Knowing whether the rider is moving | Nothing | Manual "riding / stopped" switch; later detection by GPS speed or activity | **Now** manual, automatic **postponed** |
| B9 | Remote friends, live | Nostr (a private relay), Discord gateway | Nothing required: a friend with the app or the CLI joins through Nostr | **Exists**; to be tried for real |
| B10 | Absent friends: catching up on what was said | Nothing: ephemeral Nostr, channels not kept by the mesh | Group history: Nostr events kept by the private relay and replayed on connection | **Now** (or the Discord gateway with no code, see D2) |
| B11 | Finding each other if lost | Nothing | Position sharing (geo link in v0, "position" payload later) | **v0: text link**; dedicated payload **postponed** |
| B12 | Invitation by radio exchange between riders | Noise XX private messages over BLE | Send the B1 ticket in a private message, accepted by the recipient | **Postpone** to just after v0 (small once B1 is done) |
| B13 | ESP32 on the motorcycle battery, paired with the helmet | ESP32 relay with no identity | Bluetooth Classic, identity and group key, audio codec: see Risks | **Postpone**; simulate with a Raspberry Pi |
| B14 | Smartphones as the main tool | `b2-ffi`, iOS/Android POCs with radio only | A real app (group, thread, media, riding mode); the POCs have never run | **Now**, one platform first (D8) |

## Outline impact studies

The big item is "media" content (B3, B4, B6): it touches the protocol, storage and the mesh.
The rest is local to the app or small. Sizes: S = a few days, M = one to two weeks, L = more
(estimates, untested).

| Work package | Crates touched | Protocol | Size | Points of attention |
| --- | --- | --- | --- | --- |
| Group ticket (B1) | `b2-crypto`, `b2-node`, `b2-cli`, `b2-ffi` | New meaning of the channel name; `ModAction` proven by the group key | S | The ticket is a secret: whoever has it reads everything. No revocation in v0: switch to a new group. Argon2id becomes unnecessary if the secret is random. |
| Media (B3, B6) | `b2-proto`, `b2-node`, `b2-store`, `b2-ffi`, gateways | New payload variant (manifest + chunks of 8 to 12 KiB); protocol version to bump | M | A 50 KiB image is about 5 chunks under Nostr's 16 KiB frame. On BLE, each chunk floods the whole mesh: cap it, or send over the Internet only. The gateways only send text: a link or an "[image]" mention. |
| Voice messages (B4) | `b2-ffi` + apps; codec in the app or in Rust | Reuses media | M | 10 s of Opus at 10 kbit/s is about 12 KiB, i.e. one chunk. Helmet audio session (HFP) in the background: "audio" mode on iOS, foreground service on Android. |
| Beep, TTS, riding mode (B7, B8) | Apps only | None | S | Everything goes through the audio output of the helmet already paired with the phone. The app must display nothing while riding. |
| Group history (B10) | `b2-transport-nostr`, `b2-node` | A second, stored Nostr event kind; "since" replay on connection | S to M | The relay keeps the group's encrypted traffic: it sees who posts when. Retention period to set. Absent friends catch up; the BLE mesh does not. |
| Mobile app (B14) | `platforms/ios` or `android`, `b2-ffi` | None | L | Prerequisites: fix the known defects of the BLE transport and get the POC running on the iPhone. This is the demo's critical path. |
| Voice box (B13) | Firmware to rewrite, or a new Linux target | The box becomes a full node (identity, group key) | L | See Risks: the ESP32-S3 and C6 boards are not suitable. |

Simulations proposed for what is postponed: a "convoy" scenario in `b2-transport-sim` (BLE
links that come and go with the distance between motorcycles, failover to the Internet); a
fake audio stream to measure live intercom latency and losses (B5); a Raspberry Pi with a
Bluetooth headset as the voice box (B13).

## Risks

The main risk is hardware: the ESP32 voice box as described cannot be built with the
ESP32-S3 and C6 boards. Facts marked "assumption" are to be checked before any implementation.

| Risk | Severity | Basis | Proposed mitigation |
| --- | --- | --- | --- |
| ESP32-S3 and C6 have no Bluetooth Classic, so no HFP or A2DP | Blocking for B13 | Espressif datasheets: S3 = BLE 5.0, C6 = BLE 5.3, no BR/EDR. Common motorcycle headsets (Sena, Cardo) pair over Classic HFP/A2DP (assumption for recent models). | Pi Zero 2 W or Pi 4 (Bluetooth Classic, BlueZ + PipeWire as HFP gateway); or the original ESP32 (WROVER), the only one in the family with Classic. |
| Bluetooth LE Audio (LC3) as a workaround | Major | Needs BLE 5.2 isochronous channels: absent from the S3 (5.0). ESP-IDF LE Audio support on the C6 unconfirmed (assumption). Few motorcycle headsets support LE Audio (assumption). | Do not depend on it in v0; keep watching. |
| No Bluetooth Classic in the embedded Rust stack | Major | The B2 firmware uses esp-radio + trouble-host, which only do BLE. The original ESP32's Classic goes through Bluedroid (ESP-IDF, C). | If original ESP32: ESP-IDF firmware (esp-idf-svc), a different toolchain from the current one. The Pi keeps std Rust and `b2-node` as is. |
| The box becomes a full node | Major | The ESP32 relay has no identity or key, by design. Reading the group requires the group secret. | Accept a full node on a Pi; plan for the box's panic (motorcycle theft). |
| BLE range between moving motorcycles | Major | BLE 4.x on 1M PHY, helmets and bodywork; Coded PHY does not exist on Apple (BLE study). Real range unknown (assumption). | Mobile Internet as the main link, BLE as fallback; measure on the bench, then while riding. |
| iOS in the background | Major | BLE invisible to non-Apple devices in the background (BLE study); background audio must be declared. | "Audio" mode during the trip; Nostr over 4G so as not to depend on BLE. |
| Media flooding the mesh | Major | Each chunk is relayed by everyone (TTL 7), limit of 20 packets/s per sender. | Size cap on BLE, reduced TTL for media, or media over the Internet only. |
| Group ticket leaked | Minor for a demo | Whoever has the ticket reads and writes; no revocation. | Throwaway group per roadtrip; invitation and authentication in a later package (B12). |
| Metadata on the Nostr relay | Minor | The relay sees volume and timing; with history, it also keeps the ciphertext. | A private relay, short retention, Tor as an option. |
| Road safety and rules of use | Major | Any interaction while riding is a distraction. The French highway code regulates audio devices while riding (text to be checked for systems built into the helmet). | No screen while riding, automatic playback, a single record button (the helmet's control if possible). |
| Power from the motorcycle battery | Minor | Noisy 12 V, cut when the ignition is off. | 12 V to 5 V converter on the ignition circuit, clean shutdown; SQLCipher database resilience to power cuts to be tested. |

## v0 breakdown and decisions

v0 fits in six work packages, in this order; each starts with its detailed impact study and
ends with a test on the simulated transport.

1. **Prerequisite**: fix the known defects of the BLE transport, get the POC running on an
   iPhone and an iPad, BLE campaign on the bench.
2. **Group**: group ticket (B1) and history on the private Nostr relay (B10). Testable with
   the CLI alone, no mobile.
3. **Text app**: group thread, sending text, riding/stopped switch, beep and TTS in the
   helmet (B2, B7, B8, B14).
4. **Images**: chunked media content, attachment storage, "to view when stopped" queue (B3,
   B6). Depends on package 2 for history.
5. **Voice messages**: recording through the helmet, Opus, automatic playback on the road
   (B4). Depends on package 4.
6. **Demo trial**: 3 phones in convoy (BLE and 4G), a remote friend on the CLI or on Discord
   through the gateway. Position shared as a text link (B11).

Outside v0, with a simulation in the meantime: live intercom (B5), radio invitation (B12),
voice box (B13), dedicated "position" payload.

| Decision | Options | Recommendation |
| --- | --- | --- |
| D1 Group by key | Ticket id + secret; or a channel with a random password, no code | Ticket (package 2), the random password to try things out right away |
| D2 History for absent friends | Nostr events kept on the private relay; or the Discord gateway alone (no code, but Discord reads the group in clear text) | Nostr kept; Discord to simulate the friends |
| D3 Images over BLE | Capped (e.g. 60 KiB); or Internet only | Internet only in v0, BLE after measurement |
| D4 Voice while riding | Voice messages now, live postponed; or live from the start | Voice messages now |
| D5 Codec | Opus in the app (native); or Opus in Rust in the core | Rust (`b2-ffi`), one codec for iOS, Android and Pi |
| D6 Voice box | Postpone and simulate on a Pi; buy an original ESP32; drop it | Postpone, simulate on a Pi (Zero 2 W if buying) |
| D7 Riding/stopped detection | Manual; automatic (GPS, activity) | Manual in v0 |
| D8 First platform | iOS (an iPhone and an iPad); Android | iOS, then Android |

Open questions: which helmets the riders have (brand, model, intercom already in use); how
many motorcycles and friends for the demo; acceptable retention period on the relay.
