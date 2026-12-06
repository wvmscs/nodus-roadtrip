# NodusRetis Roadtrip

An app for riders in a group, on the B2 network (NodusRetis): voice only while riding,
through the rider's Bluetooth headset; « find the others »; map when stopped.

Version française : [`README.fr.md`](README.fr.md).

## Status

First code: the rules of the app (`crates/roadtrip-core`), tested on a simulated convoy.
No interface yet. Design: [`docs/design.md`](docs/design.md)
([`docs/design.fr.md`](docs/design.fr.md)).

## Place beside B2

Roadtrip is an app on top of B2. All that is specific to Roadtrip stays in this repository.
It depends on the B2 libraries of [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis)
at a fixed version, and does not copy their code.

## Licence

GPL-3.0-or-later. See [`LICENSE`](LICENSE).
