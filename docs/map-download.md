<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Download the map in the app

The rider gets the map of the ride in the app, before departure, with the mobile network.
No file to make or to choose by hand. Then the map works without a network, and no map
server sees where the group rides (design, § 6.10). On iOS, the app shows Apple's map
instead ([`ios.md`](ios.md), I16): this document applies to Android. French version:
[`map-download.fr.md`](map-download.fr.md).

## 1. The screens

1. No map yet: one line « Pas encore de carte », one button « Télécharger la carte ».
2. Choose the zone: « Autour de moi » with a radius of 25, 50 or 100 km (the GPS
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
| M2 | The zone is a square that holds the circle of the radius around the point, at zooms 0 to a maximum zoom: a setting, 14 by default (the map enlarges zoom 14 beyond it). | Test: the square of 100 km around Paris holds the 4 cardinal points at 100 km. |
| M3 | Only the tiles of the zone are downloaded: header, root directory, the leaf directories that hold them, their data. Ranges closer than 64 KiB are merged into one request. | Test on a sample archive: the extract has exactly the tiles of the zone, the same bytes; the number of requests is counted. |
| M4 | The size shown before the download is the sum of the tiles of the zone, known from the directories. | Test: the size shown equals the data downloaded. |
| M5 | The file written is a valid PMTiles v3 archive, clustered, with the source's metadata, bounds of the zone and « © OpenStreetMap ». | Test: read back with `pmtiles` (crate); MapLibre draws it (two-nodes test). |
| M5b | The archive does not change during a download: the first answer's `ETag` is sent as `If-Match` with every later range request; a `412` starts the download again from the start, once, with the `ETag` the source has then; a second `412` gives one line. A source without `ETag`, or with a weak `ETag` only (`W/"…"`, which `If-Match` never matches, RFC 9110 13.1.1), is refused with one line. | Test: a source whose file changes in the middle answers 412; the download starts again once, the `ETag` forgotten between the two; a weak or missing `ETag` is refused. |
| M6 | A download cut (network, Annuler, app stopped) leaves no file; the next try starts again. The download writes a `.part` file, renamed when complete; the app removes the `.part` files when it starts. | Test: an error in the middle leaves no file; the `.part` files are removed at the start. |
| M7 | The maps are kept in the app's own storage: iOS `Library/Application Support/maps`, Android (later) `getFilesDir()/maps`; « Supprimer » removes the file. Uninstalling removes them. The web page (served by `b2 web`) keeps the choice of a file for now. | iPhone. |
| M8 | The source is one URL, a setting of the app (not in the code). Only HTTP range requests go to it, with nothing else of the rider (no position, no identity). The source learns the zone downloaded (the ranges give the place), not the ride. | Code read. |
| M8b | Tor as for the node (project rule): when the node's Tor setting is on (`b2_app_core::api::Me::tor`), the requests go through Tor, as B2's own HTTP clients do (`b2-lists`, `b2-blossom`: `reqwest` with `Proxy::all("socks5h://…")` to the SOCKS front of an embedded Tor, `b2_transport_direct::EmbeddedTor::on_demand` and `socks_front_shared`; the front lives as long as the app, Tor is dormant between downloads); never a fallback to a direct link. Tor off: a direct link, as the node. | Test: Tor on and Tor not reachable → one line, no direct request (counted by the test source). |
| M9 | The city is found by the phone: iOS, Core Location's geocoder (CLGeocoder), which sends the name typed to Apple; Android (later), `android.location.Geocoder`, after `isPresent()`: without a geocoder, one line, and « Autour de moi » stays. | iPhone: « Annecy ». |
| M10 | The attribution of the source's metadata (`attribution`, e.g. « © OpenStreetMap contributors ») is always visible on the map (ODbL); none in the metadata: the file is refused. | Test: the attribution is read from the sample archive's metadata. iPhone. |
| M11 | Errors give one line: no network, source not reachable, Tor not reachable, city not found. Space is checked before the download: the size of M4 plus 10 % against the free space of the folder (`statvfs`); not enough: one line, nothing downloaded. Free space not known (`statvfs` fails): one line says so; the rider can still download. | Test (source not reachable, not enough space); iPhone (no network). |

## 3. Versions and references

| Item | Version | Where | Reference |
| --- | --- | --- | --- |
| `pmtiles` crate (header, directories, tile ids, writer) | 0.28.1, feature `write` | `crates/roadtrip-core` | https://docs.rs/pmtiles/0.28.1 ; `Header::try_from_bytes`, `Directory: TryFrom<Bytes>`, `PmTilesWriter` |
| PMTiles format | v3 | — | https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md |
| Gzip of the directories | `flate2` 1.1.11 (already in the lock, through B2) | `crates/roadtrip-core` | https://docs.rs/flate2 |
| HTTP range requests | `reqwest` 0.12.28 (already in the lock, through B2) | `apps/roadtrip` | RFC 9110 § 14 |
| Source of the world map | Protomaps basemap builds (OpenStreetMap, ODbL); « hotlinking to these downloads are discouraged », copy them to your own storage | setting | https://docs.protomaps.com/basemaps/downloads |
| Free space | `libc::statvfs` (`libc` 0.2.189, in the lock) | `apps/roadtrip` | POSIX `statvfs` |
| Tor | `b2-transport-direct` (`EmbeddedTor`), the commit of nodus-retis in `Cargo.toml` | `apps/roadtrip` | as `b2-lists` (`src/lib.rs` l. 130) and `b2-blossom` (`src/lib.rs` l. 159) |
| Files to the web view | dioxus-desktop 0.7.10 `use_asset_handler` (`src/hooks.rs` l. 92): the request with its headers, the answer by the app; the app answers `Range` with 206. Dioxus mobile is dioxus-desktop on iOS and Android: dioxus 0.7.10 `src/lib.rs` l. 113 `pub use dioxus_desktop as mobile;` | `apps/roadtrip` | https://docs.rs/dioxus-desktop/0.7.10 ; RFC 9110 § 14 |
| City search (iOS) | CLGeocoder `geocodeAddressString` (iOS 5) | `crates/roadtrip-ios` | https://developer.apple.com/documentation/corelocation/clgeocoder |

## 4. Sizes

Measured on the sample archive of the PMTiles repository (Protomaps basemap, Florence
centre, 5 × 5 km, zooms 0 to 15, 6.6 MB): about 43 KB per tile at zooms 14 and 15, that is
about 14 KB per km² at zoom 14 and 53 KB per km² at zoom 15. A city centre is the densest
case; the countryside weighs several times less. Upper bounds (all as dense as Florence):

| Radius (square) | Up to zoom 14 | Up to zoom 15 |
| --- | --- | --- |
| 25 km (50 × 50 km) | ≈ 45 MB | ≈ 180 MB |
| 50 km (100 × 100 km) | ≈ 190 MB | ≈ 720 MB |
| 100 km (200 × 200 km) | ≈ 750 MB | ≈ 2.9 GB |

Hence the radii 25, 50 and 100 km and the maximum zoom 14 by default. The exact size is
shown before each download (M4); the first try on the source gives real figures for this
table.

## 5. Path

- **Use**: screens 1 to 4.
- **Update**: a zone is downloaded again by the rider (« Supprimer », then again); the
  app never downloads by itself.
- **End of life**: « Supprimer », or uninstall the app.
- **Start**: the app checks that each kept file opens (header); a broken file is said in
  one line and can be removed.

## 6. Work

- `roadtrip-core::extract`: the zone, the tile ids, the ranges to fetch, the archive to
  write; sans-IO, tested on a sample archive.
- The app: the screens; the download (`reqwest`) on the native app; the map opens the
  kept files through the app's asset handler (range requests), so the web view reads them
  without a copy.
- `roadtrip-ios`: the city (CLGeocoder).
