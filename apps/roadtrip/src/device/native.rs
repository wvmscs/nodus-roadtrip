// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The services of the device in the native app. On Android, the phone does the work:
//! `android/MainActivity.kt` (object `RoadtripDevice`) calls Android's own services (the
//! position, the microphone and the AAC codec, the playback, the system voice, Vosk, the
//! headset buttons, the ride service) and this module reaches it through JNI. The map is
//! the same as on the web (public/map.js, in the app's web view), called through
//! `document::eval`. On iOS, Apple's frameworks do the same work, through Roadtrip's crate
//! `roadtrip-ios` (docs/ios.md), called directly. On another system (the tests on a
//! computer) the phone's services are absent.

use std::path::PathBuf;
use std::sync::Mutex;

use dioxus::prelude::*;
use futures_channel::mpsc::{unbounded, UnboundedSender};
use roadtrip_core::motion::Fix;
use roadtrip_core::Lang;
use tokio::sync::oneshot;

#[cfg(any(target_os = "ios", roadtrip_check_ios))]
use ios_bridge as bridge;
#[cfg(target_os = "android")]
use jni_bridge as bridge;
#[cfg(not(any(target_os = "android", target_os = "ios", roadtrip_check_ios)))]
use no_bridge as bridge;

/// The time, in ms since 1970.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Waits `ms` milliseconds.
pub async fn sleep_ms(ms: u32) {
    tokio::time::sleep(std::time::Duration::from_millis(ms.into())).await;
}

/// The language of the phone: French when it starts with « fr », otherwise English.
pub fn lang() -> Lang {
    let tag =
        bridge::text("lang", &[]).unwrap_or_else(|| std::env::var("LANG").unwrap_or_default());
    if tag.to_ascii_lowercase().starts_with("fr") {
        Lang::Fr
    } else {
        Lang::En
    }
}

fn lang_tag(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "fr-FR",
        Lang::En => "en-GB",
    }
}

/// Reads `text` aloud with the phone's voice, after cutting what was being read.
pub fn speak(text: &str, lang: Lang) {
    bridge::call("speak", &[text, lang_tag(lang)]);
}

/// No access code in the native app.
pub fn code_in_address() -> Option<String> {
    None
}

/// The app's private storage: `/data/data/<package>/files` on Android (deleted when the
/// app is uninstalled); `ROADTRIP_APP_DIR` elsewhere (tests).
pub fn app_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    {
        let cmdline = std::fs::read("/proc/self/cmdline").map_err(|e| e.to_string())?;
        // The package name is the process name.
        let package = String::from_utf8_lossy(cmdline.split(|b| *b == 0).next().unwrap_or(&[]))
            .split(':')
            .next()
            .unwrap_or_default()
            .to_string();
        if package.is_empty() {
            return Err("no package name".into());
        }
        Ok(PathBuf::from(format!("/data/data/{package}/files")))
    }
    // The app's container: iOS gives its folder as HOME, keeps `Library/Application
    // Support` through an update and deletes it at uninstall (I6, I15).
    #[cfg(target_os = "ios")]
    {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join("Library/Application Support"))
            .ok_or_else(|| "no HOME".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        std::env::var_os("ROADTRIP_APP_DIR")
            .map(PathBuf::from)
            .ok_or_else(|| "ROADTRIP_APP_DIR is not set".into())
    }
}

fn setting_file(key: &str) -> Option<PathBuf> {
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(
        app_dir()
            .ok()?
            .join("settings")
            .join(format!("{safe}.json")),
    )
}

/// A value kept on the device between two uses, in the app's private storage.
pub fn load(key: &str) -> Option<String> {
    std::fs::read_to_string(setting_file(key)?).ok()
}

pub fn save(key: &str, value: &str) {
    let Some(file) = setting_file(key) else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, value);
}

/// What the GPS gives.
pub enum GpsEvent {
    Fix(Fix),
    /// The user refused, or the GPS gave no position.
    Error(String),
}

/// Where the phone's events go: the GPS, the microphone, the headset, and the answers
/// that a function waits for.
struct Sinks {
    gps: Option<UnboundedSender<GpsEvent>>,
    mic: Option<UnboundedSender<voice::MicEvent>>,
    headset: Option<UnboundedSender<bool>>,
    answers: Vec<(&'static str, oneshot::Sender<Result<String, String>>)>,
}

static SINKS: Mutex<Sinks> = Mutex::new(Sinks {
    gps: None,
    mic: None,
    headset: None,
    answers: Vec::new(),
});

/// Calls `method` of `RoadtripDevice`, which answers later with `nativeAnswer(method, …)`.
/// The method returns an empty text when it started, otherwise the reason.
async fn ask(method: &'static str, args: &[&str]) -> Result<String, String> {
    let (tx, rx) = oneshot::channel();
    {
        let mut s = SINKS.lock().unwrap();
        s.answers.retain(|(m, _)| *m != method);
        s.answers.push((method, tx));
    }
    match bridge::text(method, args) {
        None => Err(absent()),
        Some(why) if !why.is_empty() => Err(refusal(&why)),
        Some(_) => rx
            .await
            .unwrap_or_else(|_| Err(absent()))
            .map_err(|why| refusal(&why)),
    }
}

fn absent() -> String {
    "not available on this device".into()
}

/// A refusal of a permission said in one line (A14); other causes as given.
fn refusal(why: &str) -> String {
    let t = crate::texts::texts(lang());
    match why {
        "location-refused" => t.location_refused.into(),
        "microphone-refused" => t.microphone_refused.into(),
        "speech-refused" => t.speech_refused.into(),
        "speech-unavailable" => t.speech_unavailable.into(),
        "place-not-found" => t.map_place_not_found.into(),
        "web-view-not-found" => t.map_web_view_missing.into(),
        other => other.into(),
    }
}

/// The place of a city typed by the rider, found by the phone (docs/map-download.md, M9):
/// latitude, longitude, name.
pub async fn geocode(name: &str) -> Result<(f64, f64, String), String> {
    #[derive(serde::Deserialize)]
    struct Place {
        lat: f64,
        lon: f64,
        label: String,
    }
    match ask("geocode", &[name]).await {
        Ok(json) => {
            let p: Place = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            Ok((p.lat, p.lon, p.label))
        }
        Err(e) if e == absent() => Err(crate::texts::texts(lang()).map_city_unavailable.into()),
        Err(e) => Err(e),
    }
}

/// The GPS, followed until this value is dropped.
pub struct Gps;

impl Gps {
    /// Asks the phone for the position (Android asks the user the first time) and follows
    /// it, also with the screen locked (the ride service).
    pub fn start(tx: UnboundedSender<GpsEvent>) -> Result<Gps, String> {
        if !bridge::PRESENT {
            return Err(absent());
        }
        SINKS.lock().unwrap().gps = Some(tx);
        bridge::call("gpsStart", &[]);
        Ok(Gps)
    }
}

impl Drop for Gps {
    fn drop(&mut self) {
        SINKS.lock().unwrap().gps = None;
        bridge::call("gpsStop", &[]);
    }
}

/// The map: public/map.js in the app's web view, as on the web page.
pub mod map {
    use super::*;

    /// Runs `code` in the web view and gives what it returns, as text; `null` gives
    /// `None`.
    async fn run(code: String) -> Result<Option<String>, String> {
        let value = document::eval(&code).await.map_err(|e| e.to_string())?;
        Ok(value.as_str().map(str::to_string))
    }

    fn quoted(text: &str) -> String {
        serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
    }

    /// Opens a map kept by the app (docs/map-download.md): the web view reads it from the
    /// app's handler `maps/<file>`, with the attribution of its source (M10).
    #[cfg(not(any(target_os = "ios", roadtrip_check_ios)))]
    pub async fn open_kept(container: &str, file: &str, attribution: &str) -> Result<(), String> {
        run(format!(
            "return await roadtripMap.openUrl({}, {}, {});",
            quoted(container),
            quoted(&format!("{}/{file}", crate::maps::HANDLER)),
            quoted(attribution)
        ))
        .await
        .map(drop)
    }

    pub use crate::device::view::{Place, View};

    /// On iOS the map is Apple's (docs/ios.md, I16): a native view over the page's map
    /// area; elsewhere, `map.js` in the web view.
    pub const APPLE: bool = cfg!(any(target_os = "ios", roadtrip_check_ios));

    pub fn show(view: &View) {
        if let Ok(json) = serde_json::to_string(view) {
            if APPLE {
                bridge::call("mapShow", &[&json]);
            } else {
                document::eval(&format!("roadtripMap.show({});", quoted(&json)));
            }
        }
    }

    pub fn close() {
        if APPLE {
            document::eval("window.roadtripArea && window.roadtripArea.disconnect();");
            bridge::call("mapClose", &[]);
        } else {
            document::eval("roadtripMap.close();");
        }
    }

    /// Puts Apple's map over the element `container` and keeps it there (I18): the page
    /// sends the element's rectangle and its scroll when the element changes size and when
    /// the window does (rotation, keyboard). Returns when the map cannot be shown, with
    /// the reason (I21); otherwise runs until the screen closes.
    #[cfg(any(target_os = "ios", roadtrip_check_ios))]
    pub async fn follow(container: &str) -> Result<(), String> {
        let mut area = document::eval(&format!(
            "const el = document.getElementById({});
             if (!el) {{ return; }}
             const send = () => {{
                 const r = el.getBoundingClientRect();
                 dioxus.send([r.left, r.top, r.width, r.height, window.scrollX, window.scrollY]);
             }};
             const seen = new ResizeObserver(send);
             seen.observe(el);
             window.addEventListener('resize', send);
             window.roadtripArea = {{ disconnect() {{ seen.disconnect(); window.removeEventListener('resize', send); }} }};
             send();
             await new Promise(() => {{}});",
            quoted(container)
        ));
        while let Ok(at) = area.recv::<[f64; 6]>().await {
            let at = at.map(|v| v.to_string()).join(",");
            super::ask("mapOpen", &[&at]).await?;
        }
        Ok(())
    }
}

/// The sound: Android's microphone, AAC codec and playback.
pub mod voice {
    use super::*;
    use roadtrip_core::command::Earcon;

    /// The phone can send the voice.
    pub fn supported() -> bool {
        bridge::PRESENT
    }

    /// Asks for the microphone once, at the start of the trip; returns its name (a
    /// Bluetooth headset when one is connected).
    pub async fn prepare() -> Result<String, String> {
        ask("micPrepare", &[]).await
    }

    /// One frame of the microphone: its level (dB) and the AAC frame in base64. The level
    /// comes first; the encoder gives the frame a little later, in the same order.
    pub enum MicEvent {
        Level(f32),
        Frame(String),
    }

    /// The microphone, open until this value is dropped.
    pub struct Mic;

    impl Mic {
        pub async fn open(tx: UnboundedSender<MicEvent>) -> Result<Mic, String> {
            SINKS.lock().unwrap().mic = Some(tx);
            match ask("micOpen", &[&crate::device::air_json()]).await {
                Ok(_) => Ok(Mic),
                Err(e) => {
                    SINKS.lock().unwrap().mic = None;
                    Err(e)
                }
            }
        }
    }

    impl Drop for Mic {
        fn drop(&mut self) {
            SINKS.lock().unwrap().mic = None;
            bridge::call("micClose", &[]);
        }
    }

    /// A part of a voice message of another member, at this level (0 to 1).
    pub fn play(burst: &str, phase: &str, frames: &[String], gain: f32) {
        let frames = frames.join(",");
        let gain = gain.to_string();
        bridge::call(
            "play",
            &[burst, phase, &frames, &gain, &crate::device::air_json()],
        );
    }

    pub fn earcon(sound: Earcon) {
        let tones: Vec<(f32, u16)> = sound.tones().iter().map(|t| (t.hz, t.ms)).collect();
        if let Ok(json) = serde_json::to_string(&tones) {
            bridge::call("earcon", &[&json]);
        }
    }

    /// Gives the buttons of the headset to the app (Android's media session): play or
    /// pause to `on_press`, next or previous track to `on_command`. Once for the app.
    pub fn headset(mut on_press: impl FnMut() + 'static, mut on_command: impl FnMut() + 'static) {
        let (tx, mut rx) = unbounded::<bool>();
        {
            let mut s = SINKS.lock().unwrap();
            if s.headset.is_some() {
                return;
            }
            s.headset = Some(tx);
        }
        bridge::call("headset", &[]);
        // The buttons come from Android's thread; the screen's functions run here.
        spawn(async move {
            use futures_util::StreamExt;
            while let Some(command) = rx.next().await {
                if command {
                    on_command();
                } else {
                    on_press();
                }
            }
        });
    }
}

/// The voice commands: Vosk for Android, with the model of the language in the APK.
pub mod commands {
    use super::*;

    fn code(lang: Lang) -> &'static str {
        match lang {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    pub fn supported() -> bool {
        bridge::PRESENT
    }

    /// Unpacks the model of the language from the APK the first time (some seconds, in
    /// the background), then loads it.
    pub async fn prepare(lang: Lang) -> Result<(), String> {
        ask("commandsPrepare", &[code(lang)]).await.map(drop)
    }

    /// Listens for one command among the sentences of `grammar`, at most `max_ms`; the
    /// transcript, empty when nothing was understood.
    pub async fn listen(lang: Lang, grammar: &[String], max_ms: u32) -> Result<String, String> {
        let grammar = serde_json::to_string(grammar).map_err(|e| e.to_string())?;
        ask(
            "commandsListen",
            &[
                code(lang),
                &grammar,
                &max_ms.to_string(),
                &crate::device::air_json(),
            ],
        )
        .await
    }
}

/// The web view's head in the native app: the map's scripts and the style, which
/// index.html gives to the web page.
#[cfg_attr(not(feature = "mobile"), allow(dead_code))]
pub fn head() -> String {
    const STYLE: Asset = asset!("/public/style.css");
    const MAP_STYLE: Asset = asset!("/public/maplibre-gl.css");
    const MAPLIBRE: Asset = asset!("/public/maplibre-gl-csp.js");
    const WORKER: Asset = asset!("/public/maplibre-gl-csp-worker.js");
    const PMTILES: Asset = asset!("/public/pmtiles.js");
    const MAP: Asset = asset!("/public/map.js");
    format!(
        r#"<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<link rel="stylesheet" href="{MAP_STYLE}">
<link rel="stylesheet" href="{STYLE}">
<script>window.roadtripWorkerUrl = new URL("{WORKER}", document.baseURI).href;</script>
<script src="{MAPLIBRE}"></script>
<script src="{PMTILES}"></script>
<script src="{MAP}"></script>"#
    )
}

// --- The events of the phone, from any thread -------------------------------------------

fn gps_fix(fix: Fix) {
    if let Some(tx) = &SINKS.lock().unwrap().gps {
        let _ = tx.unbounded_send(GpsEvent::Fix(fix));
    }
}

fn gps_error(why: &str) {
    if let Some(tx) = &SINKS.lock().unwrap().gps {
        let _ = tx.unbounded_send(GpsEvent::Error(refusal(why)));
    }
}

fn mic_samples(pcm: &[f32]) {
    if let Some(tx) = &SINKS.lock().unwrap().mic {
        let _ = tx.unbounded_send(voice::MicEvent::Level(roadtrip_core::voice::level_db(pcm)));
    }
}

fn mic_frame(aac: String) {
    if let Some(tx) = &SINKS.lock().unwrap().mic {
        let _ = tx.unbounded_send(voice::MicEvent::Frame(aac));
    }
}

fn headset_button(command: bool) {
    if let Some(tx) = &SINKS.lock().unwrap().headset {
        let _ = tx.unbounded_send(command);
    }
}

fn answer(method: &str, result: Result<String, String>) {
    let mut s = SINKS.lock().unwrap();
    if let Some(i) = s.answers.iter().position(|(m, _)| *m == method) {
        let (_, tx) = s.answers.remove(i);
        let _ = tx.send(result);
    }
}

/// Without Android or iOS (the tests on a computer): no phone's services.
#[cfg(not(any(target_os = "android", target_os = "ios", roadtrip_check_ios)))]
mod no_bridge {
    pub const PRESENT: bool = false;

    pub fn call(_method: &str, _args: &[&str]) {}

    pub fn text(_method: &str, _args: &[&str]) -> Option<String> {
        None
    }

    // The receivers are used by the Android bridge only.
    #[allow(dead_code)]
    fn receivers() {
        super::gps_fix(roadtrip_core::motion::Fix {
            t_ms: 0,
            point: roadtrip_core::geo::Point::new(0.0, 0.0),
            speed_mps: None,
            heading_deg: None,
        });
        super::gps_error("");
        super::mic_samples(&[]);
        super::mic_frame(String::new());
        super::headset_button(false);
        super::answer("", Ok(String::new()));
    }
}

/// `RoadtripDevice` (android/MainActivity.kt), reached through JNI as the NodusRetis app
/// reaches its own Kotlin objects.
#[cfg(target_os = "android")]
mod jni_bridge {
    use std::sync::{Mutex, OnceLock};

    use jni::objects::{GlobalRef, JFloatArray, JObject, JString, JValue};
    use jni::sys::{jboolean, jdouble, jlong};
    use jni::{JNIEnv, JavaVM};
    use roadtrip_core::geo::Point;
    use roadtrip_core::motion::Fix;

    pub const PRESENT: bool = true;

    static VM: OnceLock<JavaVM> = OnceLock::new();
    /// The `RoadtripDevice` object, once the activity attached it.
    static DEVICE: Mutex<Option<GlobalRef>> = Mutex::new(None);

    /// Calls `f` on `RoadtripDevice`, from any thread (attached to the JVM for good), in
    /// a local frame so that its local references are freed.
    fn with_device<T>(
        f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
    ) -> Option<T> {
        let vm = VM.get()?;
        let device = DEVICE.lock().unwrap().clone()?;
        let mut env = vm.attach_current_thread_permanently().ok()?;
        let r = env.with_local_frame(16, |env| f(env, device.as_obj()));
        if r.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        r.ok()
    }

    fn text_of(env: &mut JNIEnv, s: &JString) -> Option<String> {
        if s.is_null() {
            return None;
        }
        env.get_string(s).ok().map(String::from)
    }

    /// The JNI signature of a method that takes `n` strings and returns `ret`.
    fn signature(n: usize, ret: &str) -> String {
        format!("({}){ret}", "Ljava/lang/String;".repeat(n))
    }

    fn invoke(method: &str, args: &[&str], ret: &str) -> Option<Option<String>> {
        with_device(|env, device| {
            let mut objects = Vec::new();
            for a in args {
                objects.push(JObject::from(env.new_string(a)?));
            }
            let values: Vec<JValue> = objects.iter().map(JValue::Object).collect();
            let r = env.call_method(device, method, signature(args.len(), ret), &values)?;
            if ret == "V" {
                return Ok(None);
            }
            let s = JString::from(r.l()?);
            Ok(text_of(env, &s))
        })
    }

    /// Calls a method of `RoadtripDevice` that takes strings and returns nothing.
    pub fn call(method: &str, args: &[&str]) {
        let _ = invoke(method, args, "V");
    }

    /// Calls a method that takes strings and returns a `String?`: `None` when it returns
    /// `null` or cannot be called.
    pub fn text(method: &str, args: &[&str]) -> Option<String> {
        invoke(method, args, "Ljava/lang/String;").flatten()
    }

    // --- Called by `RoadtripDevice` (Kotlin) ------------------------------------------

    /// `nativeAttach()`: the activity is created.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeAttach<'local>(
        env: JNIEnv<'local>,
        this: JObject<'local>,
    ) {
        if let Ok(vm) = env.get_java_vm() {
            let _ = VM.set(vm);
        }
        if let Ok(global) = env.new_global_ref(&this) {
            *DEVICE.lock().unwrap() = Some(global);
        }
    }

    /// `nativeFix(t, lat, lon, speed, heading)`: a position; a speed or heading below 0
    /// is unknown.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeFix<'local>(
        _env: JNIEnv<'local>,
        _this: JObject<'local>,
        t_ms: jlong,
        lat: jdouble,
        lon: jdouble,
        speed: jdouble,
        heading: jdouble,
    ) {
        super::gps_fix(Fix {
            t_ms: t_ms.max(0) as u64,
            point: Point::new(lat, lon),
            speed_mps: (speed >= 0.0).then_some(speed),
            heading_deg: (heading >= 0.0).then_some(heading),
        });
    }

    /// `nativeGpsError(why)`.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeGpsError<'local>(
        mut env: JNIEnv<'local>,
        _this: JObject<'local>,
        why: JString<'local>,
    ) {
        let why = text_of(&mut env, &why).unwrap_or_default();
        super::gps_error(&why);
    }

    /// `nativeSamples(pcm)`: one frame of the microphone, -1 to 1.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeSamples<'local>(
        env: JNIEnv<'local>,
        _this: JObject<'local>,
        pcm: JFloatArray<'local>,
    ) {
        let n = env.get_array_length(&pcm).unwrap_or(0).max(0) as usize;
        let mut buf = vec![0f32; n];
        if env.get_float_array_region(&pcm, 0, &mut buf).is_ok() {
            super::mic_samples(&buf);
        }
    }

    /// `nativeFrame(aac)`: one AAC frame, base64.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeFrame<'local>(
        mut env: JNIEnv<'local>,
        _this: JObject<'local>,
        aac: JString<'local>,
    ) {
        if let Some(aac) = text_of(&mut env, &aac) {
            super::mic_frame(aac);
        }
    }

    /// `nativeHeadset(command)`: a button of the headset; `command` for next or previous
    /// track.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeHeadset<'local>(
        _env: JNIEnv<'local>,
        _this: JObject<'local>,
        command: jboolean,
    ) {
        super::headset_button(command != 0);
    }

    /// `nativeAnswer(method, value, error)`: the end of a method that answers later.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_RoadtripDevice_nativeAnswer<'local>(
        mut env: JNIEnv<'local>,
        _this: JObject<'local>,
        method: JString<'local>,
        value: JString<'local>,
        error: JString<'local>,
    ) {
        let method = text_of(&mut env, &method).unwrap_or_default();
        let value = text_of(&mut env, &value);
        let error = text_of(&mut env, &error);
        super::answer(
            &method,
            match error {
                Some(e) => Err(e),
                None => Ok(value.unwrap_or_default()),
            },
        );
    }
}

/// Apple's frameworks, through `roadtrip-ios` (docs/ios.md): the same methods as
/// `RoadtripDevice` on Android, with the same arguments, called directly. Checked on a
/// computer with `--cfg roadtrip_check_ios`.
#[cfg(any(target_os = "ios", roadtrip_check_ios))]
mod ios_bridge {
    use std::sync::{Mutex, Once};

    use base64::Engine;
    use roadtrip_core::geo::Point;
    use roadtrip_core::motion::Fix;

    pub const PRESENT: bool = true;

    /// The sentences of the voice command being listened for: Apple's recognition is not
    /// limited to them, so its transcript is brought to the nearest one (I12).
    static GRAMMAR: Mutex<Vec<String>> = Mutex::new(Vec::new());

    struct Receivers;

    impl roadtrip_ios::Events for Receivers {
        fn fix(&self, t_ms: u64, lat: f64, lon: f64, speed: Option<f64>, heading: Option<f64>) {
            super::gps_fix(Fix {
                t_ms,
                point: Point::new(lat, lon),
                speed_mps: speed,
                heading_deg: heading,
            });
        }

        fn gps_error(&self, why: &str) {
            super::gps_error(why);
        }

        fn samples(&self, pcm: &[f32]) {
            super::mic_samples(pcm);
        }

        fn frame(&self, aac: &[u8]) {
            super::mic_frame(base64::engine::general_purpose::STANDARD.encode(aac));
        }

        fn headset(&self, command: bool) {
            super::headset_button(command);
        }

        fn answer(&self, method: &str, result: Result<String, String>) {
            let result = if method == "commandsListen" {
                let grammar = std::mem::take(&mut *GRAMMAR.lock().unwrap());
                result.map(|heard| {
                    roadtrip_core::command::closest(&heard, &grammar)
                        .unwrap_or_default()
                        .to_string()
                })
            } else {
                result
            };
            super::answer(method, result);
        }
    }

    fn attach() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| roadtrip_ios::attach(Box::new(Receivers)));
    }

    /// The tag of the speech recognition for `code` (« fr », « en »): the phone's own
    /// when it is of that language, otherwise the usual one.
    fn speech_tag(code: &str) -> String {
        let phone = roadtrip_ios::lang();
        if phone.to_ascii_lowercase().starts_with(code) {
            phone
        } else if code == "fr" {
            "fr-FR".into()
        } else {
            "en-US".into()
        }
    }

    fn arg<'a>(args: &[&'a str], i: usize) -> &'a str {
        args.get(i).copied().unwrap_or_default()
    }

    /// The methods that return nothing.
    pub fn call(method: &str, args: &[&str]) {
        attach();
        match method {
            "speak" => roadtrip_ios::speak(arg(args, 0), arg(args, 1)),
            "gpsStart" => roadtrip_ios::gps_start(),
            "gpsStop" => roadtrip_ios::gps_stop(),
            "micClose" => roadtrip_ios::mic_close(),
            "play" => {
                let frames = arg(args, 2)
                    .split(',')
                    .filter(|f| !f.is_empty())
                    .filter_map(|f| base64::engine::general_purpose::STANDARD.decode(f).ok())
                    .collect();
                let gain = arg(args, 3).parse().unwrap_or(1.0);
                roadtrip_ios::play(arg(args, 0), arg(args, 1), frames, gain);
            }
            "earcon" => {
                let tones: Vec<(f32, u16)> = serde_json::from_str(arg(args, 0)).unwrap_or_default();
                roadtrip_ios::earcon(tones);
            }
            "headset" => roadtrip_ios::headset(),
            "mapShow" => roadtrip_ios::map_show(arg(args, 0)),
            "mapClose" => roadtrip_ios::map_close(),
            _ => {}
        }
    }

    /// The methods that return a text: an empty text when a method that answers later
    /// started, otherwise the reason; `None` for a method that does not exist here.
    pub fn text(method: &str, args: &[&str]) -> Option<String> {
        attach();
        Some(match method {
            "lang" => roadtrip_ios::lang(),
            "micPrepare" => roadtrip_ios::mic_prepare(),
            "micOpen" => roadtrip_ios::mic_open(),
            "geocode" => roadtrip_ios::geocode(arg(args, 0)),
            "mapOpen" => {
                let mut area = [0.0; 6];
                for (slot, v) in area.iter_mut().zip(arg(args, 0).split(',')) {
                    *slot = v.parse().unwrap_or_default();
                }
                roadtrip_ios::map_open(area)
            }
            "commandsPrepare" => roadtrip_ios::commands_prepare(&speech_tag(arg(args, 0))),
            "commandsListen" => {
                let grammar: Vec<String> = serde_json::from_str(arg(args, 1)).unwrap_or_default();
                *GRAMMAR.lock().unwrap() = grammar.clone();
                let max_ms = arg(args, 2).parse().unwrap_or(5_000);
                roadtrip_ios::commands_listen(&speech_tag(arg(args, 0)), grammar, max_ms)
            }
            _ => return None,
        })
    }
}
