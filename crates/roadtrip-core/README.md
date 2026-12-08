# roadtrip-core

The rules of NodusRetis Roadtrip, without hardware, network or interface. Design:
[`docs/design.md`](../../docs/design.md).

## Features

- `geo`: distance and direction between two positions; the side of a point seen by the
  rider (`Side`: ahead, ahead on the right…), or the compass point when stopped.
- `motion`: riding or stopped, from the GPS speed (or from the positions when the GPS
  gives no speed), smoothed, with a hysteresis: riding after 5 s above 10 km/h, stopped
  after 60 s below (settings). A button forces either mode.
- `command`: the voice commands in French and in English (`parse`), the choice of a
  spoken name with the question when two names sound alike (`resolve`, `which`), the
  confirmation sound and sentence of each command, and the grammar given to the speech
  recognition (`grammar`: only the sentences of the commands and the names of the group);
  the sentence of the grammar nearest to a free transcript (`closest`), for a speech
  recognition that takes no grammar (iOS).
- `voice`: when the microphone sends to the group (`Talk`): push to talk (press, release,
  or one button that toggles), or open intercom (opens after a few frames of voice, with
  the frames just before, closes after a silence; settings `intercom`). The short sounds
  (`Earcon::tones`) and the level of a frame (`level_db`).
- `announce`: a text of the group while riding: a sound, or the text read aloud (without
  Markdown marks and links, cut at 200 characters); the messages kept for the stop
  (`Inbox`).
- `exchange`: the private exchange with one member: call, ring, answer, back to the
  group, call timeout; where the voice goes and the level of the group meanwhile. The
  steps of a call travel in the group (`wire::Message::Call`, for one member, ignored by
  the others); the voice goes privately.
- `guidance`: « find the others », nearest first, positions too old left out:
  « Paul, 2,3 km, devant à droite ».
- `wire`: the data shared in the group (position, position hidden, meeting point), one
  version byte then `postcard`, at most 4 KiB; the steps of a private call. B2 carries it as the data of the app
  `org.nodusretis.roadtrip` (`b2 app-data`, event `app_data`).
- `settings`: the settings and their default values (threshold, push to talk, passenger
  mode, position every 30 s while riding, metrology on).
- `sim`: a convoy on a synthetic route (riders, delays, Bluetooth range): the modes, the
  Bluetooth links that come and go with the distance, the positions sent and the
  guidance, tested together.
- `trip`: the state of one rider during a trip. The GPS readings go in; the data to share
  comes out at the rate of the mode, or at once when the mode changes. The data of the
  other members goes in; their last positions, the meeting point and the guidance come
  out. An old data received late does not undo a newer one; « hide my position » stops
  the positions at once.

## Place in the app

Used by the app (`apps/roadtrip`). It does not depend on B2: the
app gives the bytes of `wire` to the B2 core of the device.
