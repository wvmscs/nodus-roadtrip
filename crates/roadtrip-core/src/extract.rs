// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The map of a zone, taken from a PMTiles archive of the world (docs/map-download.md).
//!
//! Only the tiles of the zone come over the network: the header and the root directory
//! (the first 16 KiB, as the format guarantees), the leaf directories that hold the
//! zone's tiles, the metadata and the tiles themselves, with near ranges merged into one
//! request (M3). The size is known before the tiles are fetched (M4). The archive written
//! is a PMTiles v3 archive of the zone (M5). The source is a trait: the app gives one that
//! goes through HTTP range requests (Tor or not, `ETag` and `If-Match`, M5b, M8b); the
//! tests give one in memory.

use std::collections::BTreeMap;
use std::future::Future;
use std::io::{Read, Seek, Write};

use bytes::Bytes;
use pmtiles::{Compression, DirEntry, Directory, Header, PmTilesWriter, TileCoord, TileId};

/// The bytes that hold the header and the root directory (PMTiles v3: « the header and
/// root directory must be in the first 16,384 bytes »).
pub const FIRST_BYTES: u64 = 16_384;
/// Two ranges closer than this are fetched in one request (M3).
pub const MERGE_GAP: u64 = 64 * 1024;
/// The default maximum zoom (M2, docs/map-download.md § 4).
pub const MAX_ZOOM: u8 = 14;
/// Web Mercator's latitude limit.
const MAX_LAT: f64 = 85.051_128_78;

/// A range of bytes of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Range {
    pub offset: u64,
    pub length: u64,
}

impl Range {
    fn end(self) -> u64 {
        self.offset + self.length
    }
}

/// Why a fetch failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetch {
    /// The archive changed since the first request (`412` to `If-Match`, M5b).
    Changed,
    /// Any other failure, in one line for the rider (M11).
    Failed(String),
}

/// Where the archive of the world is read: one range at a time.
pub trait Source {
    /// The bytes of `range`, exactly.
    fn get(&mut self, range: Range) -> impl Future<Output = Result<Bytes, Fetch>> + Send;
    /// Forgets the version of the archive (its `ETag`): the next request takes the version
    /// the source has now. [`download`] calls it before it starts again after a change.
    fn restart(&mut self);
}

/// The zone of the map: a square around a point, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Zone {
    /// The square that holds the circle of `radius_km` around the point (M2).
    #[must_use]
    pub fn around(lat: f64, lon: f64, radius_km: f64) -> Self {
        // One degree of latitude: 111.32 km; of longitude: that, times cos(latitude).
        let dlat = radius_km / 111.32;
        let north = (lat + dlat).min(MAX_LAT);
        let south = (lat - dlat).max(-MAX_LAT);
        // The widest parallel of the square is the one nearest to a pole.
        let widest = north.abs().max(south.abs()).to_radians().cos().max(0.01);
        let dlon = (radius_km / (111.32 * widest)).min(180.0);
        Self {
            west: (lon - dlon).max(-180.0),
            south,
            east: (lon + dlon).min(180.0),
            north,
        }
    }

    /// The tile ids of the zone from zoom 0 to `max_zoom`, in increasing order.
    #[must_use]
    pub fn tile_ids(&self, max_zoom: u8) -> Vec<u64> {
        let mut ids = Vec::new();
        for z in 0..=max_zoom {
            let (x0, x1) = (lon_x(self.west, z), lon_x(self.east, z));
            let (y0, y1) = (lat_y(self.north, z), lat_y(self.south, z));
            for x in x0..=x1 {
                for y in y0..=y1 {
                    ids.push(TileId::from(TileCoord::new(z, x, y).expect("in range")).value());
                }
            }
        }
        ids.sort_unstable();
        ids
    }
}

fn lon_x(lon: f64, z: u8) -> u32 {
    let n = f64::from(1_u32 << z);
    (((lon + 180.0) / 360.0 * n).floor() as i64).clamp(0, i64::from((1_u32 << z) - 1)) as u32
}

fn lat_y(lat: f64, z: u8) -> u32 {
    let n = f64::from(1_u32 << z);
    let r = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let y = (1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (y.floor() as i64).clamp(0, i64::from((1_u32 << z) - 1)) as u32
}

/// One tile of the zone in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub id: u64,
    pub at: Range,
}

/// What is known of the source before the tiles are fetched.
#[derive(Debug)]
pub struct Plan {
    header: Header,
    /// The metadata (JSON), uncompressed.
    metadata: String,
    attribution: String,
    tiles: Vec<Tile>,
    max_zoom: u8,
    zone: Zone,
}

impl Plan {
    /// The bytes of the tiles to fetch (M4): each content once.
    #[must_use]
    pub fn size(&self) -> u64 {
        let mut seen: Vec<Range> = self.tiles.iter().map(|t| t.at).collect();
        seen.sort_unstable();
        seen.dedup();
        seen.iter().map(|r| r.length).sum()
    }

    /// The number of tiles of the zone that the source has.
    #[must_use]
    pub fn tiles(&self) -> usize {
        self.tiles.len()
    }

    /// The attribution of the source's metadata, to show on the map (M10).
    #[must_use]
    pub fn attribution(&self) -> &str {
        &self.attribution
    }

    /// The requests that fetch the tiles: near ranges merged (M3).
    #[must_use]
    pub fn requests(&self) -> Vec<Range> {
        merge(self.tiles.iter().map(|t| t.at), MERGE_GAP)
    }
}

/// Reads what the source says of the zone: header, directories, metadata (M3, M4).
///
/// # Errors
/// The source fails or changes, or its archive is not a PMTiles v3 archive this code
/// reads, or its metadata has no attribution (M10).
pub async fn plan<S: Source>(source: &mut S, zone: Zone, max_zoom: u8) -> Result<Plan, Fetch> {
    let first = source
        .get(Range {
            offset: 0,
            length: FIRST_BYTES,
        })
        .await?;
    let header = Header::try_from_bytes(first.clone()).map_err(bad)?;
    let internal = header.internal_compression();
    let root_end = header.root_offset() + header.root_length();
    if root_end > first.len() as u64 {
        return Err(Fetch::Failed(
            "the root directory is not in the first 16 KiB".into(),
        ));
    }
    let root = directory(
        internal,
        first.slice(header.root_offset() as usize..root_end as usize),
    )?;
    let max_zoom = max_zoom.min(header.max_zoom);
    let ids = zone.tile_ids(max_zoom);

    // The leaf directories: fetched level by level, merged, until each id is resolved.
    let mut leaves: BTreeMap<u64, Directory> = BTreeMap::new();
    let tiles = loop {
        let mut wanted: Vec<Range> = Vec::new();
        let mut tiles = Vec::new();
        for &id in &ids {
            match lookup(&header, &root, &leaves, id) {
                Look::Tile(at) => tiles.push(Tile { id, at }),
                Look::Leaf(at) => wanted.push(at),
                Look::None => {}
            }
        }
        if wanted.is_empty() {
            break tiles;
        }
        wanted.sort_unstable();
        wanted.dedup();
        for request in merge(wanted.iter().copied(), MERGE_GAP) {
            let bytes = source.get(request).await?;
            for leaf in wanted
                .iter()
                .filter(|r| r.offset >= request.offset && r.end() <= request.end())
            {
                let from = (leaf.offset - request.offset) as usize;
                let dir = directory(internal, bytes.slice(from..from + leaf.length as usize))?;
                leaves.insert(leaf.offset, dir);
            }
        }
    };

    let metadata = if header.metadata_length() == 0 {
        String::new()
    } else {
        let raw = source
            .get(Range {
                offset: header.metadata_offset(),
                length: header.metadata_length(),
            })
            .await?;
        String::from_utf8(decompress(internal, &raw)?).map_err(bad)?
    };
    let attribution =
        attribution(&metadata).ok_or_else(|| Fetch::Failed("the map has no attribution".into()))?;
    Ok(Plan {
        header,
        metadata,
        attribution,
        tiles,
        max_zoom,
        zone,
    })
}

/// Fetches the tiles of `plan` and writes the archive of the zone to `out` (M5).
/// `progress` gets the bytes fetched and the total; `cancelled` stops at the next request.
///
/// # Errors
/// The source fails or changes, writing fails, or the download is cancelled.
pub async fn fetch<S: Source, W: Write + Seek>(
    source: &mut S,
    plan: &Plan,
    out: W,
    mut progress: impl FnMut(u64, u64),
    cancelled: impl Fn() -> bool,
) -> Result<(), Fetch> {
    let total: u64 = plan.requests().iter().map(|r| r.length).sum();
    let mut done = 0;
    let mut data: Vec<(Range, Bytes)> = Vec::new();
    for request in plan.requests() {
        if cancelled() {
            return Err(Fetch::Failed("cancelled".into()));
        }
        let bytes = source.get(request).await?;
        if bytes.len() as u64 != request.length {
            return Err(Fetch::Failed("the source gave a short answer".into()));
        }
        done += request.length;
        progress(done, total);
        data.push((request, bytes));
    }
    let h = &plan.header;
    let z = &plan.zone;
    let mut writer = PmTilesWriter::new(h.tile_type)
        .precompressed(h.tile_compression)
        .min_zoom(0)
        .max_zoom(plan.max_zoom)
        .bounds(z.west, z.south, z.east, z.north)
        .center((z.west + z.east) / 2.0, (z.south + z.north) / 2.0)
        .center_zoom(plan.max_zoom.min(10))
        .metadata(plan.metadata.clone())
        .create(out)
        .map_err(bad)?;
    for tile in &plan.tiles {
        let (range, bytes) = data
            .iter()
            .find(|(r, _)| tile.at.offset >= r.offset && tile.at.end() <= r.end())
            .ok_or_else(|| Fetch::Failed("a tile was not fetched".into()))?;
        let from = (tile.at.offset - range.offset) as usize;
        let coord = TileCoord::from(TileId::new(tile.id).map_err(bad)?);
        writer
            .add_tile(coord, &bytes[from..from + tile.at.length as usize])
            .map_err(bad)?;
    }
    writer.finalize().map_err(bad)
}

/// Downloads the zone: [`plan`] then [`fetch`]; when the source changes in the middle
/// (M5b), once more from the start. Nothing is written to `out` before every tile is
/// fetched: a failed or cancelled try leaves it as it was.
///
/// # Errors
/// As [`plan`] and [`fetch`]; a second change is an error.
pub async fn download<S: Source, W: Write + Seek>(
    source: &mut S,
    zone: Zone,
    max_zoom: u8,
    out: &mut W,
    mut progress: impl FnMut(u64, u64),
    cancelled: impl Fn() -> bool,
) -> Result<Plan, Fetch> {
    let mut again = true;
    loop {
        let attempt = async {
            let plan = plan(source, zone, max_zoom).await?;
            fetch(source, &plan, &mut *out, &mut progress, &cancelled).await?;
            Ok(plan)
        };
        match attempt.await {
            Err(Fetch::Changed) if again => {
                again = false;
                source.restart();
            }
            other => return other,
        }
    }
}

/// The attribution of a metadata JSON (`attribution`), without its HTML: what the map
/// shows (M10).
#[must_use]
pub fn attribution(metadata: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(metadata).ok()?;
    let html = json.get("attribution")?.as_str()?;
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    let text = text.replace("&copy;", "©").replace("&amp;", "&");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Ranges sorted and merged when closer than `gap`.
#[must_use]
pub fn merge(ranges: impl Iterator<Item = Range>, gap: u64) -> Vec<Range> {
    let mut all: Vec<Range> = ranges.collect();
    all.sort_unstable();
    let mut out: Vec<Range> = Vec::new();
    for r in all {
        match out.last_mut() {
            Some(last) if r.offset <= last.end() + gap => {
                let end = last.end().max(r.end());
                last.length = end - last.offset;
            }
            _ => out.push(r),
        }
    }
    out
}

enum Look {
    Tile(Range),
    Leaf(Range),
    None,
}

fn lookup(header: &Header, root: &Directory, leaves: &BTreeMap<u64, Directory>, id: u64) -> Look {
    let Ok(tile_id) = TileId::new(id) else {
        return Look::None;
    };
    let mut dir = root;
    loop {
        let Some(entry) = dir.find_tile_id(tile_id) else {
            return Look::None;
        };
        if !entry.is_leaf() {
            return Look::Tile(at(header.data_offset(), entry));
        }
        let leaf = at(header.leaf_offset(), entry);
        match leaves.get(&leaf.offset) {
            Some(next) => dir = next,
            None => return Look::Leaf(leaf),
        }
    }
}

fn at(section: u64, entry: &DirEntry) -> Range {
    Range {
        offset: section + entry.offset(),
        length: u64::from(entry.length()),
    }
}

fn directory(compression: Compression, bytes: Bytes) -> Result<Directory, Fetch> {
    Directory::try_from(Bytes::from(decompress(compression, &bytes)?)).map_err(bad)
}

fn decompress(compression: Compression, bytes: &[u8]) -> Result<Vec<u8>, Fetch> {
    match compression {
        Compression::None => Ok(bytes.to_vec()),
        Compression::Gzip => {
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(bytes)
                .read_to_end(&mut out)
                .map_err(bad)?;
            Ok(out)
        }
        other => Err(Fetch::Failed(format!(
            "directories compressed with {other:?}"
        ))),
    }
}

fn bad(e: impl std::fmt::Display) -> Fetch {
    Fetch::Failed(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pmtiles::TileType;
    use std::io::Cursor;
    use std::sync::OnceLock;

    /// The content of a synthetic tile: its coordinates, repeated (no real map data).
    fn content(z: u8, x: u32, y: u32) -> Vec<u8> {
        format!("{z}/{x}/{y};")
            .repeat(1 + (x as usize % 7))
            .into_bytes()
    }

    /// A synthetic world, zooms 0 to 9: enough tiles for leaf directories.
    fn world() -> Bytes {
        static WORLD: OnceLock<Bytes> = OnceLock::new();
        WORLD
            .get_or_init(|| {
                let mut out = Cursor::new(Vec::new());
                let mut w = PmTilesWriter::new(TileType::Mvt)
                    .precompressed(Compression::None)
                    .min_zoom(0)
                    .max_zoom(9)
                    .metadata(
                        r#"{"attribution":"<a href=\"https://www.openstreetmap.org/copyright\">&copy; OpenStreetMap contributors</a>"}"#,
                    )
                    .create(&mut out)
                    .unwrap();
                let mut coords = Vec::new();
                for z in 0..=9_u8 {
                    for x in 0..(1_u32 << z) {
                        for y in 0..(1_u32 << z) {
                            coords.push(TileCoord::new(z, x, y).unwrap());
                        }
                    }
                }
                coords.sort_by_key(|c| TileId::from(*c).value());
                for c in coords {
                    w.add_tile(c, &content(c.z(), c.x(), c.y())).unwrap();
                }
                w.finalize().unwrap();
                Bytes::from(out.into_inner())
            })
            .clone()
    }

    /// An archive in memory; from request `changed_from` on (counted from 1), it answers
    /// as a source whose archive changed (`412`).
    struct Memory {
        bytes: Bytes,
        requests: Vec<Range>,
        changed_from: Option<usize>,
        restarts: usize,
    }

    impl Source for Memory {
        fn get(&mut self, range: Range) -> impl Future<Output = Result<Bytes, Fetch>> + Send {
            self.requests.push(range);
            let answer = if self.changed_from.is_some_and(|n| self.requests.len() >= n) {
                Err(Fetch::Changed)
            } else {
                let end = (range.end() as usize).min(self.bytes.len());
                Ok(self.bytes.slice(range.offset as usize..end))
            };
            std::future::ready(answer)
        }

        fn restart(&mut self) {
            self.restarts += 1;
        }
    }

    fn memory(bytes: Bytes) -> Memory {
        Memory {
            bytes,
            requests: Vec::new(),
            changed_from: None,
            restarts: 0,
        }
    }

    fn run<F: Future>(f: F) -> F::Output {
        // The futures of these tests never wait: one poll is enough.
        let mut f = std::pin::pin!(f);
        match f
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => unreachable!("a memory source never waits"),
        }
    }

    const ANNECY: (f64, f64) = (45.9, 6.13);

    /// Every tile of an archive, with its bytes.
    fn tiles_of(archive: Bytes) -> Vec<(u64, Vec<u8>)> {
        let mut source = memory(archive);
        let whole = Zone {
            west: -180.0,
            south: -MAX_LAT,
            east: 180.0,
            north: MAX_LAT,
        };
        let p = run(plan(&mut source, whole, 9)).unwrap();
        p.tiles
            .iter()
            .map(|t| (t.id, run(source.get(t.at)).unwrap().to_vec()))
            .collect()
    }

    #[test]
    fn the_square_holds_the_circle() {
        let (lat, lon) = (48.8566, 2.3522);
        let z = Zone::around(lat, lon, 100.0);
        let dlat = 100.0 / 111.32;
        let dlon = 100.0 / (111.32 * f64::to_radians(lat).cos());
        assert!(z.north >= lat + dlat && z.south <= lat - dlat);
        assert!(z.east >= lon + dlon && z.west <= lon - dlon);
    }

    #[test]
    fn near_ranges_are_merged() {
        let r = |offset, length| Range { offset, length };
        let got = merge(
            [r(100, 10), r(0, 10), r(500_000, 5), r(110 + MERGE_GAP, 1)].into_iter(),
            MERGE_GAP,
        );
        assert_eq!(got, vec![r(0, 111 + MERGE_GAP), r(500_000, 5)]);
    }

    #[test]
    fn the_attribution_comes_from_the_metadata() {
        let m = r#"{"attribution":"<a href=\"https://www.openstreetmap.org/copyright\" target=\"_blank\">&copy; OpenStreetMap contributors</a>"}"#;
        assert_eq!(
            attribution(m).as_deref(),
            Some("© OpenStreetMap contributors")
        );
        assert_eq!(attribution("{}"), None);
        assert_eq!(attribution(r#"{"attribution":" "}"#), None);
    }

    #[test]
    fn only_the_tiles_of_the_zone_are_fetched_and_written() {
        // The synthetic world has leaf directories, as the real one.
        let header = Header::try_from_bytes(world().slice(..FIRST_BYTES as usize)).unwrap();
        assert!(header.leaf_length() > 0);
        let mut source = memory(world());
        let zone = Zone::around(ANNECY.0, ANNECY.1, 25.0);
        let mut out = Cursor::new(Vec::new());
        let plan = run(download(
            &mut source,
            zone,
            9,
            &mut out,
            |_, _| {},
            || false,
        ))
        .unwrap();
        assert_eq!(plan.attribution(), "© OpenStreetMap contributors");
        let ids = zone.tile_ids(9);
        assert_eq!(plan.tiles(), ids.len());
        // The archive written has every tile of the zone, and only those, with the same bytes.
        let written = tiles_of(Bytes::from(out.into_inner()));
        assert_eq!(written.len(), ids.len());
        for (id, data) in written {
            assert!(
                ids.binary_search(&id).is_ok(),
                "tile {id} is outside the zone"
            );
            let c = TileCoord::from(TileId::new(id).unwrap());
            assert_eq!(data, content(c.z(), c.x(), c.y()));
        }
        // The requests stay near the zone (M3): far fewer bytes than the world.
        let fetched: u64 = source.requests.iter().map(|r| r.length).sum();
        assert!(
            fetched < source.bytes.len() as u64 / 10,
            "{fetched} of {}",
            source.bytes.len()
        );
    }

    #[test]
    fn the_size_is_known_before_the_tiles() {
        let mut source = memory(world());
        let zone = Zone::around(ANNECY.0, ANNECY.1, 25.0);
        let p = run(plan(&mut source, zone, 9)).unwrap();
        let before = source.requests.len();
        let mut out = Cursor::new(Vec::new());
        let mut fetched = 0;
        run(fetch(
            &mut source,
            &p,
            &mut out,
            |done, _| fetched = done,
            || false,
        ))
        .unwrap();
        let tiles: u64 = source.requests[before..].iter().map(|r| r.length).sum();
        assert_eq!(fetched, tiles);
        assert!(p.size() <= tiles && tiles <= p.size() + MERGE_GAP * p.requests().len() as u64);
    }

    #[test]
    fn a_change_of_the_source_starts_again_once() {
        let zone = Zone::around(ANNECY.0, ANNECY.1, 25.0);
        // The archive changes at the 3rd request, then answers again: a second try ends it.
        let mut source = memory(world());
        source.changed_from = Some(3);
        let first = run(plan(&mut source, zone, 9));
        assert_eq!(first.unwrap_err(), Fetch::Changed);
        source.changed_from = None;
        source.requests.clear();
        let mut out = Cursor::new(Vec::new());
        assert!(run(download(
            &mut source,
            zone,
            9,
            &mut out,
            |_, _| {},
            || false
        ))
        .is_ok());
        // An archive that keeps changing: the second change is an error.
        let mut source = memory(world());
        source.changed_from = Some(3);
        let mut out = Cursor::new(Vec::new());
        let twice = run(download(
            &mut source,
            zone,
            9,
            &mut out,
            |_, _| {},
            || false,
        ));
        assert_eq!(twice.unwrap_err(), Fetch::Changed);
        // Started twice: the third request of the first try, the first of the second; the
        // version of the archive forgotten once, between the two.
        assert_eq!(source.requests.len(), 4);
        assert_eq!(source.restarts, 1);
    }

    #[test]
    fn a_cancelled_download_writes_nothing() {
        let mut source = memory(world());
        let zone = Zone::around(ANNECY.0, ANNECY.1, 25.0);
        let mut out = Cursor::new(Vec::new());
        let r = run(download(&mut source, zone, 9, &mut out, |_, _| {}, || true));
        assert_eq!(r.unwrap_err(), Fetch::Failed("cancelled".into()));
        assert!(out.into_inner().is_empty());
    }
}
