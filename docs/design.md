# NodusRetis Roadtrip: design

Version française : [`design.fr.md`](design.fr.md).

NodusRetis Roadtrip is an app for riders in a group. It runs on smartphones and tablets. It
uses the B2 network (NodusRetis). While riding, it exchanges only sound, through the rider's
Bluetooth headset. When stopped, it shows the map and the messages.

This document is a proposal. The decisions already made are in § 11.

## 1. Functions

1. The app uses the device's B2 core. If a B2 core is already installed, it uses that one.
2. It reads the device's GPS position, only if the user agrees.
3. It uses the rider's Bluetooth headset and microphone (or another audio device).
4. Above 10 km/h, it exchanges only sound with one or more groups of riders.
5. The rider selects a group by voice. The rider goes to a private exchange with one
   person, then back to the group. A sound confirms each command.
6. Other B2 devices can take part: join a group, call a rider privately, transcribe voice to
   text and read a text aloud, on request.
7. A guidance function helps to « find the others ».
8. Below 10 km/h, it shows the map.

## 2. Principles

| No. | Principle |
| --- | --- |
| P1 | **The B2 core stays as small as possible.** Roadtrip is an app on top of B2. All that is specific to Roadtrip is in the app and in its repository. The B2 core is not the sum of the apps. |
| P2 | **One B2 core per device.** One identity, and contacts and groups shared by all the B2 apps of the device. |
| P3 | **Nothing leaves the device without end-to-end encryption.** Only the members of the group can read the position and the voice. Tor is on by default. |
| P4 | **While riding, sound only.** No text or picture on the screen above the speed threshold, except in passenger mode. |
| P5 | **The same functions on all the platforms** of the app (iOS, Android; computer and web page for the participants who do not ride). |
| P6 | **No fixed value in the code.** Thresholds and rates are settings, with a default value. |

## 3. What B2 already gives

| Need | B2 function |
| --- | --- |
| Group of riders | Permanent server: end-to-end encrypted group, invitation by link, history kept for absent members |
| Links between motorcycles | Bluetooth mesh when the motorcycles are near; Internet (4G/5G) through Tor otherwise |
| Group voice | Live voice in an encrypted group (AAC-LC 16 kHz, 16 kbit/s) |
| Private exchange | Private call between two contacts, end-to-end encrypted |
| Pictures and files | Encrypted files, kept until they are read |
| Power | Full, Eco and Auto modes, set by the app |
| Access to the core | Local control interface of the B2 node, already used by the NodusRetis apps |

## 4. What B2 adds: one generic function

B2 adds **app data in a group**. An app sends an opaque content in a group, with the app's
identifier. B2 encrypts it like the other contents of the group, carries it, and gives it to
the apps with the same identifier. B2 does not interpret this content.

Roadtrip uses it for the position, the meeting point and the « riding » state of a member.
Other apps can use it for their own data. The bitchat apps ignore this content.

For Roadtrip, B2 adds nothing else.

The **ESP32 boxes** extend the Bluetooth network: they are ad hoc Wi-Fi or LoRa gateways
between the motorcycles. This is a generic extension of the B2 network, useful to all the
apps. It is done in B2, apart from Roadtrip.

## 5. What the app contains

| Part | Role |
| --- | --- |
| Roadtrip rules (Rust library, no hardware, no interface) | Riding/stopped state; analysis of the voice commands; distance and direction to a member; format of the position and of the meeting point. Tested without a device. |
| Device services | GPS; Bluetooth audio route; headset buttons; the device's speech recognition and speech synthesis. One part for iOS, one for Android. |
| Interface (Rust, Dioxus) | Riding screen; « to see when stopped » queue; map. The same interface on all the platforms. |
| Offline maps | One OpenStreetMap map per region, downloaded before departure. |
| Link to the B2 core | Uses the device's B2 core (§ 7), or a core inside the app if there is none. |

The app depends on the B2 libraries at a fixed version. It does not copy their code.

## 6. Operation

### 6.1 Position and speed

1. The app asks for access to the position « while using the app ».
2. Without this access, all works except the position, the map and the guidance. The
   change between riding and stopped is then manual.
3. The position goes to the group only, encrypted. It never goes to a public channel.
4. The rate of sending is a setting. It is lower when stopped.
5. A gesture or the command « hide my position » stops the sending. The sending also stops
   at the end of the roadtrip. The panic command erases the kept positions.

### 6.2 Riding and stopped

1. The speed comes from the GPS, smoothed.
2. The threshold is a setting. Default value: 10 km/h.
3. The app goes to riding after some seconds above the threshold. It goes to stopped after a
   longer time below it. Thus, a red light does not change the mode.
4. A button forces riding or stopped.
5. **Passenger mode**: a passenger can lift the « sound only » limit. The passenger then
   sees the full screen while riding.

### 6.3 Bluetooth headset

1. The user pairs the headset in the system settings. iOS does not let an app do the pairing.
2. During the exchanges, the app uses the « hands-free » profile of the headset: microphone
   and earphones.
3. The sound works with the screen off and the app in the background.
4. The sound of a navigation app is lowered while a person speaks.

### 6.4 Group voice while riding

1. Two modes, chosen by each rider:
    - **push to talk**: the rider pushes the button of the headset or of the handlebar to
      speak;
    - **open intercom**: the microphone sends only when the rider speaks.
2. The voice is encrypted with the group key.
3. It goes through the Bluetooth mesh when the motorcycles are near, and through the
   Internet through Tor otherwise.
4. Each rider sends one stream only. The use of mobile data stays low.

### 6.5 Nothing to read while riding

1. The screen shows only the active group, the state of the headset and a large « Talk »
   button.
2. A text received is signalled by a sound, or read aloud. This is a setting.
3. The pictures and files received wait in a « to see when stopped » queue.

### 6.6 Voice commands

1. A long push on the headset button starts listening for one command. There is no wake
   word: the microphone does not listen all the time.
2. The speech recognition runs on the device. Nothing goes to an external service.
3. The commands are a closed list, in French and in English:

    | Command | Effect |
    | --- | --- |
    | « group *name* » | Go to this group |
    | « private *nickname* » | Call this person privately |
    | « back to group » | End the private exchange and go back to the group |
    | « where are the others » | Voice guidance to the members |
    | « read the messages » | Read aloud the texts received |
    | « silence » | Mute the group voice |
    | « hide my position » | Stop sending the position |

4. Each command has its own confirmation sound, then a short sentence, for example « Group
   Alpes ».
5. If two names sound alike, the app asks: « Paul or Paula? ».
6. Each contact and each group can have a spoken name, different from its nickname.

### 6.7 Private exchange and back to the group

1. « Private Paul » starts a private call, end-to-end encrypted.
2. An incoming call is announced: « Paul calls ». The headset button or « answer » takes it.
3. During the private exchange, the group voice is lowered. The microphone is used only for
   the private exchange.
4. « Back to group », or the end of the call, goes back to the group. A distinct sound
   confirms it.

### 6.8 Other B2 devices

1. A computer, a web page or a tablet joins a roadtrip group. The person hears the group
   voice, speaks, and calls a rider privately.
2. The transcription of voice to text and the reading of a text aloud happen on request, on
   the device that asks for them.

### 6.9 Find the others

1. While riding, the guidance is spoken: « Paul, 2.3 km, ahead on the right ». The direction
   is given relative to the rider's direction.
2. The guidance is given on request, or at an interval that is a setting.
3. A member can set a meeting point for the whole group.
4. For a road route, Roadtrip gives the member's position to the device's navigation app.

### 6.10 Map when stopped

1. Below the threshold, the map shows the members, the meeting point and the recent track.
2. The maps come from OpenStreetMap. Each region is one file, downloaded before departure.
3. Thus, no map server sees the position, and the map works without a network.
4. On iOS, the map is Apple's map, online, by the owner's choice: no download, and Apple
   sees the zones shown ([`ios.md`](ios.md), I16).

### 6.11 Power

1. While riding, the app puts the B2 core in Full mode.
2. When stopped, the GPS is read less often and the core goes back to Auto mode.

### 6.12 Metrology

1. The metrology mode records a log of events, to analyse the roadtrip afterwards: changes
   between riding and stopped, links (Bluetooth, Internet), voice latency, losses, battery,
   voice commands recognised or not.
2. It is on by default in the first versions. It is a setting.
3. The log stays on the device, encrypted. It leaves the device only if the user exports it.
   The panic command erases it.

## 7. B2 core on each device

| Device | Operation |
| --- | --- |
| Computer | The B2 service of the computer, as for the NodusRetis apps. |
| Android and iOS | Roadtrip has its own core, apart from the NodusRetis app if it is installed. Each app has its own identity. A synchronisation between the two cores, for the user's benefit only, may be studied later. |

## 8. Repository and publication

1. Roadtrip has its own repository, `nodus-roadtrip`, under the GPL-3.0-or-later licence.
2. The repository holds the app, its documentation and its published releases.
3. It depends on the B2 libraries at a fixed version.

## 9. Steps

Each step ends with a test on the simulated network, then on simulated Android devices that
replay a GPS track.

1. **Generic B2 function**: app data in a group.
2. **Rules and simulation**: library of the Roadtrip rules; « convoy » scenario (Bluetooth
   links that come and go with the distance).
3. **Position**: GPS with consent, riding/stopped, shared position, map, guidance.
4. **Sound**: Bluetooth headset, group voice, sounds and reading of texts while riding.
5. **Voice**: voice commands, confirmations, private exchange and back to the group.
6. **Phones**: Roadtrip with its own core, Android then iOS.
7. **Convoy test**: three motorcycles and one participant on a computer, metrology mode on.
   Headsets: Shoei with Sena, and Apple Bluetooth earphones.

## 10. Known limits

| Limit | Consequence | Counter-measure |
| --- | --- | --- |
| Voice latency through Tor (assumption: 0.5 to 1 s, to measure) | Hinders the open intercom | Push to talk by default; Bluetooth mesh when the motorcycles are near |
| Bluetooth range between moving motorcycles (unknown, to measure) | The mesh alone is not sufficient | Mobile Internet as the main link |
| The ESP32-S3 and C6 have no Bluetooth Classic | No B2 box paired with the headset on these chips | The smartphone stays the rider's audio device; the boxes are gateways (§ 4) |
| Road safety | Any interaction while riding distracts | Sound only, short commands, headset button |

## 11. Decisions

| No. | Question | Decision |
| --- | --- | --- |
| Q1 | A separate app in the stores, or a mode of the NodusRetis app? | A separate app, Roadtrip, that shares the B2 core |
| Q2 | Group voice: push to talk, open intercom, or both? | Both; push to talk by default |
| Q3 | Can a passenger lift the « sound only » limit? | Yes (passenger mode) |
| Q4 | Maps: regions downloaded before departure, or online maps through Tor? | Downloaded regions |
| Q5 | Default rate of sending the position while riding? | 30 s |
| Q6 | Voice commands: headset button, or wake word? | Headset button |
| Q7 | During a private exchange, is the group voice muted or lowered? | Lowered; the microphone is used only for the private exchange |
| Q8 | Is the voice latency through Tor acceptable? | Yes; measured at step 4 |
| Q9 | Which headsets for the tests? | Shoei with Sena; Apple Bluetooth earphones |
