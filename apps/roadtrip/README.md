# roadtrip (the app)

NodusRetis Roadtrip, in a web browser for now. The rules are in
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
  the access code of `b2 web` and chooses a channel of the node as the group. The app then
  gives its data to the group (position, « position hidden », meeting point), as the data
  of the app `org.nodusretis.roadtrip`, and receives the data of the other members. B2
  encrypts it for the members of the group. The demo shares nothing.

Not yet: the sound of the headset, the voice commands, the native apps (iOS, Android).

## Build and try

```sh
cargo install dioxus-cli --version 0.7.10 --locked
cd apps/roadtrip
dx build --platform web --release        # target/dx/roadtrip/release/web/public
dx serve --platform web                  # http://localhost:8080
```

With a B2 group: the user's node serves the built app with `b2 web`.

```sh
b2 web --page target/dx/roadtrip/release/web/public
```

The browser gives the position only to a page served over HTTPS, or from `localhost`.

## Files

| File | Contents |
| --- | --- |
| `src/app.rs` | The screens |
| `src/device.rs` | The services of the device: clock, language, GPS, voice, storage, map |
| `src/group.rs` | The link to the B2 group, through the HTTP API of `b2 web` |
| `src/demo.rs` | The simulated convoy |
| `src/texts.rs` | The texts in French and in English |
| `public/map.js` | The map: MapLibre GL JS with the region file, kept in the browser |
| `public/maplibre-gl.*`, `public/pmtiles.js` | Third-party scripts, see [`THIRD_PARTY.md`](../../THIRD_PARTY.md) |
