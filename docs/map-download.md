<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Download the map in the app

The rider gets the map of the ride in the app, before departure, with the mobile network.
No file to make or to choose by hand. Then the map works without a network, and no map
server sees where the group rides (design, § 6.10). French version:
[`map-download.fr.md`](map-download.fr.md).

## 1. The screens

1. No map yet: one line « Pas encore de carte », one button « Télécharger la carte ».
2. Choose the zone: « Autour de moi » with a radius of 50, 100 or 200 km (the GPS
   position), or a city typed by the rider. The zone is drawn on a sketch; the size is
   shown before the download.
3. The download: a bar, megabytes done and left; « Annuler ». It goes on when the rider
   leaves this screen.
4. The maps on the phone: name, radius, size, date; « Supprimer »; « Télécharger une
   autre zone ». The map when stopped shows the zones kept.

## 2. Requirements

| # | Requirement | Control |
| --- | --- | --- |
| M1 | Without a map, the stopped screen shows only the line and the button of screen 1. | iPhone: first launch. |
| M2 | The zone is a square that holds the circle of the radius around the point, at zooms 0 to the source's maximum. | Test: the square of 100 km around Paris holds the 4 cardinal points at 100 km. |
| M3 | Only the tiles of the zone are downloaded: header, root directory, the leaf directories that hold them, their data. Ranges closer than 64 KiB are merged into one request. | Test on a sample archive: the extract has exactly the tiles of the zone, the same bytes; the number of requests is counted. |
| M4 | The size shown before the download is the sum of the tiles of the zone, known from the directories. | Test: the size shown equals the data downloaded. |
| M5 | The file written is a valid PMTiles v3 archive, clustered, with the source's metadata, bounds of the zone and « © OpenStreetMap ». | Test: read back with `pmtiles` (crate); MapLibre draws it (two-nodes test). |
| M6 | A download cut (network, Annuler, app stopped) leaves no file; the next try starts again. | Test: an error in the middle leaves no file. |
| M7 | The maps are kept in the app's container (iOS: Library/Application Support/maps); « Supprimer » removes the file. Uninstalling removes them. | iPhone. |
| M8 | The source is one URL, a setting of the app (not in the code). Only HTTP range requests go to it; nothing else of the rider (no position, no identity). | Code read. |
| M9 | The city is found by the phone (iOS: Core Location's geocoder, CLGeocoder). | iPhone: « Annecy ». |
| M10 | « © OpenStreetMap » is always visible on the map (ODbL). | iPhone. |
| M11 | Errors give one line: no network, source not reachable, not enough space, city not found. | Test (source not reachable); iPhone (no network). |

## 3. Versions and references

| Item | Version | Where | Reference |
| --- | --- | --- | --- |
| `pmtiles` crate (header, directories, tile ids, writer) | 0.28.1, feature `write` | `crates/roadtrip-core` | https://docs.rs/pmtiles/0.28.1 ; `Header::try_from_bytes`, `Directory: TryFrom<Bytes>`, `PmTilesWriter` |
| PMTiles format | v3 | — | https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md |
| Gzip of the directories | `flate2` 1.1.11 (already in the lock, through B2) | `crates/roadtrip-core` | https://docs.rs/flate2 |
| HTTP range requests | `reqwest` 0.12.28 (already in the lock, through B2) | `apps/roadtrip` | RFC 9110 § 14 |
| Source of the world map | Protomaps basemap builds (OpenStreetMap, ODbL); « hotlinking to these downloads are discouraged », copy them to your own storage | setting | https://docs.protomaps.com/basemaps/downloads |
| Files to the web view | dioxus-desktop 0.7.10 `use_asset_handler` (`src/hooks.rs` l. 92): the request with its headers, the answer by the app; the app answers `Range` with 206 | `apps/roadtrip` | https://docs.rs/dioxus-desktop/0.7.10 ; RFC 9110 § 14 |
| City search (iOS) | CLGeocoder `geocodeAddressString` (iOS 5) | `crates/roadtrip-ios` | https://developer.apple.com/documentation/corelocation/clgeocoder |

## 4. Path

- **Use**: screens 1 to 4.
- **Update**: a zone is downloaded again by the rider (« Supprimer », then again); the
  app never downloads by itself.
- **End of life**: « Supprimer », or uninstall the app.
- **Start**: the app checks that each kept file opens (header); a broken file is said in
  one line and can be removed.

## 5. Work

- `roadtrip-core::extract`: the zone, the tile ids, the ranges to fetch, the archive to
  write; sans-IO, tested on a sample archive.
- The app: the screens; the download (`reqwest`) on the native app; the map opens the
  kept files through the app's asset handler (range requests), so the web view reads them
  without a copy.
- `roadtrip-ios`: the city (CLGeocoder).
