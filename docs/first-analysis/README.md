<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# "Motorcycle roadtrip" demo: first specification and analysis

The owner's first specification of the roadtrip demo (November 2026) and its analysis
against B2 as it was then. They led to NodusRetis Roadtrip; the current design is
[`docs/design.md`](../design.md). These texts are kept as they were written, as history.

| File | Contents |
| --- | --- |
| `README.md` | The owner's specification (below), English reference version |
| [`ANALYSIS.md`](ANALYSIS.md) | Analysis of 1 November 2026: needs compared with B2's current state, impact studies, risks, v0 breakdown, decisions D1 to D8 |
| [`README.fr.md`](README.fr.md), [`ANALYSIS.fr.md`](ANALYSIS.fr.md) | Original French versions |

Each change derived from this demo starts with an impact study, and the owner decides case by
case whether to implement it now or postpone it with a simulation in the meantime.

---

# Specification of a demo application using B2

## Purpose

This sample application aims to validate B2's various concepts by putting them to work on a
practical case.

- We will not try to fill every missing feature in one go.
- We will decide case by case whether to add a feature right away or to postpone it and use
  a simulation in the meantime.
- Impact studies will always be carried out before implementation.

## What the application is for

- A group of motorcyclists gets together for a roadtrip.
- They need to stay in touch to share observations during the trip or to help each other.
- Friends and relatives who are not with them want to get news and talk with them now and
  then, or even to find them again if they get lost.
- For riders on the road, only voice communication is acceptable (over Bluetooth, through
  the helmet's microphones and earpieces). When stopped, text and images can be exchanged.

## How it works

- The roadtrip is represented by a B2 meeting group, created ad hoc.
- Riders and friends have access to the exchanges in the group and can send text messages,
  voice or images to it.
- In v0, knowing the group's public key is enough to take part. Later, a better way to
  invite and authenticate will have to be put in place. For riders who are together, this
  could be a B2 radio exchange between them.
- Images received by riders on the road are stored locally and delivered once they stop.
- Texts received by riders on the road are signalled to them (beep beep) or read out if the
  receiving device has a text-to-speech (TTS) engine.

## Technical arrangements

- Smartphones are the main tool.
- But some ESP32 boards, running the B2 stack and the application, powered by the
  motorcycle's battery and invited into the group over Bluetooth, could be an alternative
  for voice only (Bluetooth pairing with the helmet).

## Analysis

See [`ANALYSIS.md`](ANALYSIS.md).
