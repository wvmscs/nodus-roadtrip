# NodusRetis Roadtrip

An app for riders in a group, on the B2 network (NodusRetis): voice only while riding,
through the rider's Bluetooth headset; « find the others »; map when stopped.

Version française : [`README.fr.md`](README.fr.md).

## Status

- `crates/roadtrip-core`: the rules of the app, tested on a simulated convoy.
- `apps/roadtrip`: the app, in a web browser for now: the riding screen (sound only), the
  stopped screen (offline map, group, meeting point), the GPS with the user's consent, and
  a demo with a simulated convoy. The page served by `b2 web` of a B2 node shares the
  position with a group of the node, gives the group voice (push to talk or open
  intercom, headset button) and says or reads the texts that arrive while riding.

Test between two B2 nodes: [`tests/two-nodes`](tests/two-nodes).

Design: [`docs/design.md`](docs/design.md)
([`docs/design.fr.md`](docs/design.fr.md)). First specification and analysis of the demo, kept
as history: [`docs/first-analysis/`](docs/first-analysis/README.md).

## Place beside B2

Roadtrip is an app on top of B2. All that is specific to Roadtrip stays in this repository.
It depends on the B2 libraries of [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis)
at a fixed version, and does not copy their code.

## Licence

GPL-3.0-or-later. See [`LICENSE`](LICENSE).
