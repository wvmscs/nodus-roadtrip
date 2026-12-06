<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Test on two Android phones

The Roadtrip app on two Android phones (emulators). On each phone, Roadtrip's own node
serves the Roadtrip page; the two nodes meet through the Internet (Nostr relays, through
Tor).

```sh
ROADTRIP_DEVICES=<serial a>,<serial b> tests/android/run.sh <roadtrip.apk> <screenshots folder>
```

The APK is a test build (`ROADTRIP_WEB_DEBUG=1`): the test drives the page of each phone
through the Chrome DevTools protocol, over adb. Each phone gets a synthetic position with
`adb emu geo fix` (two points 1.4 km apart in Florence). The two nodes join the channel
`#rt-test` with a password drawn at random.

| Check | What |
| --- | --- |
| RA-01 | On each phone, Roadtrip's node serves the page and logs it in: no code to type |
| RA-02 | Each phone shows the other member at 1.4 km, from the phone's GPS |
| RA-03 | « Où sont les autres ? » is read by the phone's voice (TextToSpeech) |
| RA-04 | rt-a talks to the group with the phone's AAC encoder: rt-b decodes its voice |
| RA-05 | No error on either page |
