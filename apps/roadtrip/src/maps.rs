// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The maps kept on the phone and their download (docs/map-download.md): the native app
//! only. The rules are in `roadtrip_core::extract`; here are the HTTP range requests
//! (through Tor when the node's Tor is on, M8b), the `ETag` (M5b), the folder of the maps
//! (M7), the free space (M11) and the file served to the map of the web view.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use b2_transport_direct::EmbeddedTor;
use bytes::Bytes;
use roadtrip_core::extract::{self, Fetch, Plan, Range, Source, Zone};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

/// The name of the asset handler: the web view reads a map at `maps/<file>`.
pub const HANDLER: &str = "maps";
/// The margin of free space beyond the size of a map (M11).
const MARGIN: f64 = 1.10;

/// A map kept on the phone (screen 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The file, in the folder of the maps.
    pub file: String,
    /// What the rider chose: « Autour de moi » or the city.
    pub name: String,
    pub radius_km: u32,
    pub bytes: u64,
    /// The day of the download, `YYYY-MM-DD`.
    pub day: String,
    /// The attribution of the source, shown on the map (M10).
    pub attribution: String,
}

/// The folder of the maps, in the app's own storage (M7).
pub fn dir() -> Result<PathBuf, String> {
    Ok(crate::device::app_dir()?.join("maps"))
}

fn index(dir: &Path) -> PathBuf {
    dir.join("maps.json")
}

/// The maps kept, newest first. A file that is gone or does not open is left out
/// (the start-up check, docs/map-download.md § 5).
pub fn list() -> Vec<Kept> {
    let Ok(dir) = dir() else {
        return Vec::new();
    };
    let kept: Vec<Kept> = std::fs::read_to_string(index(&dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    kept.into_iter()
        .filter(|k| opens(&dir.join(&k.file)))
        .collect()
}

/// A kept file opens when its header is a PMTiles v3 header.
fn opens(file: &Path) -> bool {
    use std::io::Read;
    let mut head = [0_u8; 127];
    std::fs::File::open(file)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && pmtiles::Header::try_from_bytes(Bytes::copy_from_slice(&head)).is_ok()
}

fn write_list(dir: &Path, kept: &[Kept]) -> Result<(), String> {
    let json = serde_json::to_string(kept).map_err(|e| e.to_string())?;
    std::fs::write(index(dir), json).map_err(|e| e.to_string())
}

/// Removes the `.part` files a stopped app left (M6): called when the app starts, before
/// any download.
pub fn clean() {
    if let Ok(dir) = dir() {
        clean_in(&dir);
    }
}

fn clean_in(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Removes a kept map: its file and its line (« Supprimer »).
pub fn remove(file: &str) -> Result<(), String> {
    let dir = dir()?;
    let kept: Vec<Kept> = list().into_iter().filter(|k| k.file != file).collect();
    let _ = std::fs::remove_file(dir.join(file));
    write_list(&dir, &kept)
}

/// The bytes free for the app in `dir` (POSIX `statvfs`).
fn free(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a struct to fill.
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some(s.f_bavail as u64 * s.f_frsize as u64)
}

/// The source: HTTP range requests to one URL, with the `ETag` of the first answer sent as
/// `If-Match` with the next ones (M5b).
pub struct Http {
    client: reqwest::Client,
    url: String,
    etag: Option<String>,
}

impl Source for Http {
    fn get(
        &mut self,
        range: Range,
    ) -> impl std::future::Future<Output = Result<Bytes, Fetch>> + Send {
        let mut request = self.client.get(&self.url).header(
            reqwest::header::RANGE,
            format!("bytes={}-{}", range.offset, range.offset + range.length - 1),
        );
        if let Some(etag) = &self.etag {
            request = request.header(reqwest::header::IF_MATCH, etag.clone());
        }
        let first = self.etag.is_none();
        let etag = &mut self.etag;
        async move {
            let answer = request.send().await.map_err(|e| Fetch::Failed(cause(e)))?;
            match answer.status() {
                reqwest::StatusCode::PRECONDITION_FAILED => return Err(Fetch::Changed),
                reqwest::StatusCode::PARTIAL_CONTENT => {}
                s => return Err(Fetch::Failed(format!("the source answered {s}"))),
            }
            if first {
                let tag = answer
                    .headers()
                    .get(reqwest::header::ETAG)
                    .and_then(|v| v.to_str().ok());
                *etag = Some(strong(tag)?);
            }
            let bytes = answer.bytes().await.map_err(|e| Fetch::Failed(cause(e)))?;
            if bytes.len() as u64 != range.length && range.offset != 0 {
                return Err(Fetch::Failed("the source gave a short answer".into()));
            }
            Ok(bytes)
        }
    }

    fn restart(&mut self) {
        self.etag = None;
    }
}

/// The `ETag` of the first answer, sent back in `If-Match`. `If-Match` compares strongly
/// (RFC 9110, 13.1.1): a weak tag (`W/"…"`) never matches, so every range would answer
/// `412`. No tag, or a weak one: the source does not suit (M5b).
fn strong(tag: Option<&str>) -> Result<String, Fetch> {
    match tag {
        None => Err(Fetch::Failed("the source gives no ETag".into())),
        Some(t) if t.starts_with("W/") => Err(Fetch::Failed(
            "the source gives a weak ETag only: it does not suit".into(),
        )),
        Some(t) => Ok(t.to_string()),
    }
}

/// The cause of a network error, without the URL.
fn cause(e: reqwest::Error) -> String {
    if e.is_connect() || e.is_timeout() {
        "no network, or the source is not reachable".into()
    } else {
        e.without_url().to_string()
    }
}

/// The embedded Tor, its SOCKS front and the hosts the front lets through.
type Tor = (EmbeddedTor, SocketAddr, Arc<RwLock<Vec<String>>>);
/// The embedded Tor of the downloads and its SOCKS front: started at the first download
/// through Tor, kept for the app's life, dormant between downloads (M8b).
static TOR: OnceCell<Tor> = OnceCell::const_new();

/// The client to `url`: through Tor when `tor` is on, never with a fallback (M8b).
pub async fn client(url: &str, tor: bool) -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder().user_agent("NodusRetis Roadtrip");
    if !tor {
        return builder.build().map_err(|e| e.to_string());
    }
    let target = {
        let u = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
        let host = u
            .host_str()
            .ok_or("the map source has no host")?
            .to_string();
        format!("{host}:{}", u.port_or_known_default().unwrap_or(443))
    };
    let (tor, socks, allowed) = TOR
        .get_or_try_init(|| async {
            let dir = crate::device::app_dir()?.join("maps-tor");
            let tor = EmbeddedTor::on_demand(&dir)
                .await
                .map_err(|e| e.to_string())?;
            let allowed = Arc::new(RwLock::new(Vec::new()));
            let socks = tor
                .socks_front_shared(allowed.clone())
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((tor, socks, allowed))
        })
        .await?;
    tor.set_dormant(false);
    if let Ok(mut list) = allowed.write() {
        if !list.contains(&target) {
            list.push(target);
        }
    }
    let proxy = reqwest::Proxy::all(format!("socks5h://{socks}")).map_err(|e| e.to_string())?;
    builder.proxy(proxy).build().map_err(|e| e.to_string())
}

/// Lets the Tor of the downloads sleep.
fn rest() {
    if let Some((tor, _, _)) = TOR.get() {
        tor.set_dormant(true);
    }
}

/// What the source says of a zone before the download: the size, and whether it fits
/// (screen 2, M4, M11).
pub struct Estimate {
    pub bytes: u64,
    /// `None`: the free space is not known (`statvfs` failed); the screen says so (M11).
    pub fits: Option<bool>,
}

/// Reads the size of the zone at the source.
pub async fn estimate(url: &str, tor: bool, zone: Zone, max_zoom: u8) -> Result<Estimate, String> {
    let mut source = Http {
        client: client(url, tor).await?,
        url: url.to_string(),
        etag: None,
    };
    let plan = extract::plan(&mut source, zone, max_zoom)
        .await
        .map_err(line);
    rest();
    let bytes = plan?.size();
    let dir = dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let fits = free(&dir).map(|f| bytes as f64 * MARGIN <= f as f64);
    Ok(Estimate { bytes, fits })
}

/// Downloads a zone and keeps it (screen 3): written to a `.part` file, renamed when
/// complete; a failure or `Annuler` leaves no file (M6).
#[allow(clippy::too_many_arguments)]
pub async fn download(
    url: &str,
    tor: bool,
    zone: Zone,
    max_zoom: u8,
    name: &str,
    radius_km: u32,
    progress: impl FnMut(u64, u64),
    cancelled: impl Fn() -> bool,
) -> Result<Kept, String> {
    let dir = dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let file = format!("{stamp}.pmtiles");
    let part = dir.join(format!("{file}.part"));
    let result = async {
        let mut source = Http {
            client: client(url, tor).await?,
            url: url.to_string(),
            etag: None,
        };
        let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let plan: Plan =
            extract::download(&mut source, zone, max_zoom, &mut out, progress, cancelled)
                .await
                .map_err(line)?;
        out.sync_all().map_err(|e| e.to_string())?;
        std::fs::rename(&part, dir.join(&file)).map_err(|e| e.to_string())?;
        Ok::<_, String>(plan)
    }
    .await;
    rest();
    let plan = match result {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    let bytes = std::fs::metadata(dir.join(&file))
        .map(|m| m.len())
        .unwrap_or_default();
    let kept = Kept {
        file,
        name: name.to_string(),
        radius_km,
        bytes,
        day: day(stamp),
        attribution: plan.attribution().to_string(),
    };
    let mut all = list();
    all.insert(0, kept.clone());
    write_list(&dir, &all)?;
    Ok(kept)
}

/// The day `YYYY-MM-DD` of a Unix time, in UTC (« days from civil », H. Hinnant).
fn day(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn line(f: Fetch) -> String {
    match f {
        Fetch::Changed => "the map of the source changed during the download: try again".into(),
        Fetch::Failed(e) => e,
    }
}

/// Answers the web view's request for `maps/<file>`, with `Range` (206), as pmtiles.js
/// reads an archive.
#[cfg_attr(not(feature = "mobile"), allow(dead_code))]
pub fn serve(request: &http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
    use http::{Response, StatusCode};
    use std::io::{Read, Seek, SeekFrom};
    let not_found = || {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new())
            .unwrap()
    };
    let name = request
        .uri()
        .path()
        .trim_start_matches('/')
        .trim_start_matches(HANDLER)
        .trim_start_matches('/');
    // Only a file of the list: no path out of the folder.
    let Some(kept) = list().into_iter().find(|k| k.file == name) else {
        return not_found();
    };
    let Ok(dir) = dir() else {
        return not_found();
    };
    let Ok(mut f) = std::fs::File::open(dir.join(&kept.file)) else {
        return not_found();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or_default();
    let range = request
        .headers()
        .get("range")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(|v| v.split_once('-'))
        .and_then(|(a, b)| {
            let a: u64 = a.parse().ok()?;
            let b: u64 = if b.is_empty() {
                len.saturating_sub(1)
            } else {
                b.parse().ok()?
            };
            (a <= b && a < len).then_some((a, b.min(len - 1)))
        });
    let (a, b) = range.unwrap_or((0, len.saturating_sub(1)));
    let mut body = vec![0; (b + 1 - a) as usize];
    if f.seek(SeekFrom::Start(a))
        .and_then(|_| f.read_exact(&mut body))
        .is_err()
    {
        return not_found();
    }
    Response::builder()
        .status(if range.is_some() {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header("Content-Type", "application/octet-stream")
        .header("Accept-Ranges", "bytes")
        .header("Content-Range", format!("bytes {a}-{b}/{len}"))
        .header("ETag", format!("\"{}\"", kept.file))
        .body(body)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_of_a_time() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_796_688_000), "2026-12-08");
    }

    #[test]
    fn a_weak_or_missing_etag_is_refused() {
        assert_eq!(strong(Some("\"abc\"")), Ok("\"abc\"".to_string()));
        assert!(strong(Some("W/\"abc\"")).is_err());
        assert!(strong(None).is_err());
    }

    #[test]
    fn the_part_files_of_a_stopped_app_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("1.pmtiles.part"), b"half").unwrap();
        std::fs::write(dir.path().join("2.pmtiles"), b"whole").unwrap();
        std::fs::write(dir.path().join("maps.json"), b"[]").unwrap();
        clean_in(dir.path());
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["2.pmtiles", "maps.json"]);
    }

    /// A real source over HTTP (`Range`, `ETag`), without Tor: `ROADTRIP_TEST_MAP_URL`
    /// names a PMTiles archive that covers Florence; `ROADTRIP_APP_DIR` an empty folder.
    #[tokio::test]
    #[ignore]
    async fn a_zone_from_a_real_source() {
        let Ok(url) = std::env::var("ROADTRIP_TEST_MAP_URL") else {
            return;
        };
        let zone = Zone::around(43.7696, 11.2558, 1.0);
        let size = estimate(&url, false, zone, 14).await.unwrap();
        assert!(size.bytes > 0 && size.fits == Some(true));
        let mut calls = 0;
        let kept = download(
            &url,
            false,
            zone,
            14,
            "Firenze",
            1,
            |_, _| calls += 1,
            || false,
        )
        .await
        .unwrap();
        assert!(calls > 0);
        assert!(!kept.attribution.is_empty());
        assert_eq!(
            list().first().map(|k| k.file.clone()),
            Some(kept.file.clone())
        );
        // The web view reads it back by ranges, as pmtiles.js.
        let request = http::Request::get(format!("/{HANDLER}/{}", kept.file))
            .header("Range", "bytes=0-6")
            .body(Vec::new())
            .unwrap();
        let answer = serve(&request);
        assert_eq!(answer.status(), http::StatusCode::PARTIAL_CONTENT);
        assert_eq!(answer.body().as_slice(), b"PMTiles");
        remove(&kept.file).unwrap();
        assert!(list().is_empty());
    }
}
