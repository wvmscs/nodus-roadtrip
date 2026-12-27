// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The services of the device, in the browser: the clock, the language, the GPS, the
//! voice that reads the guidance, the storage of the settings, the map (MapLibre with a
//! region file, public/map.js), the sound (public/voice.js) and the voice commands
//! (public/commands.js).

use futures_channel::mpsc::UnboundedSender;
use roadtrip_core::geo::Point;
use roadtrip_core::motion::Fix;
use roadtrip_core::Lang;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// The time, in ms since 1970.
pub fn now_ms() -> u64 {
    js_sys::Date::now() as u64
}

/// Waits `ms` milliseconds.
pub async fn sleep_ms(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

/// The language of the browser: French when it starts with « fr », otherwise English.
pub fn lang() -> Lang {
    let language = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_default();
    if language.to_ascii_lowercase().starts_with("fr") {
        Lang::Fr
    } else {
        Lang::En
    }
}

/// Reads `text` aloud, after cutting what was being read.
pub fn speak(text: &str, lang: Lang) {
    let Some(synth) = web_sys::window().and_then(|w| w.speech_synthesis().ok()) else {
        return;
    };
    let Ok(utterance) = web_sys::SpeechSynthesisUtterance::new_with_text(text) else {
        return;
    };
    utterance.set_lang(match lang {
        Lang::Fr => "fr-FR",
        Lang::En => "en-GB",
    });
    synth.cancel();
    synth.speak(&utterance);
}

/// The access code given in the page's address (`#code=…`), by a program that opens the
/// page for its user. Taken once: the address no longer shows it.
pub fn code_in_address() -> Option<String> {
    let window = web_sys::window()?;
    let hash = window.location().hash().ok()?;
    let code = hash.strip_prefix("#code=")?.to_string();
    if let Ok(history) = window.history() {
        let path = window.location().pathname().unwrap_or_default();
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&path));
    }
    (!code.is_empty()).then_some(code)
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// A value kept on the device between two visits.
pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

pub fn save(key: &str, value: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, value);
    }
}

/// What the GPS gives.
pub enum GpsEvent {
    Fix(Fix),
    /// The user refused, or the GPS gave no position.
    Error(String),
}

/// The GPS, followed until this value is dropped.
pub struct Gps {
    id: i32,
    _ok: Closure<dyn FnMut(web_sys::Position)>,
    _err: Closure<dyn FnMut(web_sys::PositionError)>,
}

impl Gps {
    /// Asks the browser for the position (it asks the user the first time) and follows it.
    pub fn start(tx: UnboundedSender<GpsEvent>) -> Result<Gps, String> {
        let geo = web_sys::window()
            .ok_or("no window")?
            .navigator()
            .geolocation()
            .map_err(|_| "no GPS".to_string())?;
        let ok_tx = tx.clone();
        let ok = Closure::<dyn FnMut(web_sys::Position)>::new(move |p: web_sys::Position| {
            let c = p.coords();
            let fix = Fix {
                t_ms: p.timestamp() as u64,
                point: Point::new(c.latitude(), c.longitude()),
                speed_mps: c.speed().filter(|s| s.is_finite()),
                heading_deg: c.heading().filter(|h| h.is_finite()),
            };
            let _ = ok_tx.unbounded_send(GpsEvent::Fix(fix));
        });
        let err =
            Closure::<dyn FnMut(web_sys::PositionError)>::new(move |e: web_sys::PositionError| {
                // A refusal is said in one line, with what does not work (A14).
                let why = if e.code() == web_sys::PositionError::PERMISSION_DENIED {
                    crate::texts::texts(lang()).location_refused.to_string()
                } else {
                    e.message()
                };
                let _ = tx.unbounded_send(GpsEvent::Error(why));
            });
        let options = web_sys::PositionOptions::new();
        options.set_enable_high_accuracy(true);
        options.set_maximum_age(0);
        let id = geo
            .watch_position_with_error_callback_and_options(
                ok.as_ref().unchecked_ref(),
                Some(err.as_ref().unchecked_ref()),
                &options,
            )
            .map_err(|e| format!("{e:?}"))?;
        Ok(Gps {
            id,
            _ok: ok,
            _err: err,
        })
    }
}

impl Drop for Gps {
    fn drop(&mut self) {
        if let Some(geo) = web_sys::window().and_then(|w| w.navigator().geolocation().ok()) {
            geo.clear_watch(self.id);
        }
    }
}

/// The map: public/map.js.
pub mod map {
    use super::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = roadtripMap, js_name = choose, catch)]
        fn js_choose(container: &str, file: &web_sys::File) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripMap, js_name = restore, catch)]
        fn js_restore(container: &str) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripMap, js_name = show, catch)]
        fn js_show(json: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = roadtripMap, js_name = close, catch)]
        fn js_close() -> Result<(), JsValue>;
    }

    pub(super) fn message(e: JsValue) -> String {
        e.dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.message()))
            .or_else(|| e.as_string())
            .unwrap_or_else(|| format!("{e:?}"))
    }

    async fn name(promise: Result<js_sys::Promise, JsValue>) -> Result<Option<String>, String> {
        let value = wasm_bindgen_futures::JsFuture::from(promise.map_err(message)?)
            .await
            .map_err(message)?;
        Ok(value.as_string())
    }

    /// Opens the region file chosen in the file input `input_id`, keeps it on the device
    /// for the next visits, and returns its name.
    pub async fn choose(container: &str, input_id: &str) -> Result<Option<String>, String> {
        let file = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(input_id))
            .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
            .and_then(|i| i.files())
            .and_then(|f| f.get(0));
        match file {
            Some(file) => name(js_choose(container, &file)).await,
            None => Ok(None),
        }
    }

    /// Opens the region file kept on the device, if there is one, and returns its name.
    pub async fn restore(container: &str) -> Result<Option<String>, String> {
        name(js_restore(container)).await
    }

    pub use crate::device::view::{Place, View};

    pub fn show(view: &View) {
        if let Ok(json) = serde_json::to_string(view) {
            let _ = js_show(&json);
        }
    }

    pub fn close() {
        let _ = js_close();
    }
}

/// The sound: public/voice.js.
pub mod voice {
    use super::*;
    use roadtrip_core::command::Earcon;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = supported, catch)]
        fn js_supported() -> Result<bool, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = configure, catch)]
        fn js_configure(json: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = prepare, catch)]
        fn js_prepare() -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = open, catch)]
        fn js_open(
            on_samples: &Closure<dyn FnMut(js_sys::Float32Array)>,
            on_frame: &Closure<dyn FnMut(String)>,
        ) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = close, catch)]
        fn js_close() -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = play, catch)]
        fn js_play(
            burst: &str,
            phase: &str,
            frames: js_sys::Array,
            gain: f32,
        ) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = earcon, catch)]
        fn js_earcon(json: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = roadtripVoice, js_name = headset, catch)]
        fn js_headset(
            on_press: &Closure<dyn FnMut()>,
            on_command: &Closure<dyn FnMut()>,
        ) -> Result<bool, JsValue>;
    }

    /// The browser can send the voice: WebCodecs with AAC, and the microphone.
    pub fn supported() -> bool {
        js_configure(&crate::device::air_json()).is_ok() && js_supported().unwrap_or(false)
    }

    /// Asks for the microphone once, at the start of the trip; returns its name (a
    /// Bluetooth headset when one is connected).
    pub async fn prepare() -> Result<String, String> {
        let promise = js_prepare().map_err(map::message)?;
        let label = wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map_err(refused)?;
        Ok(label.as_string().unwrap_or_default())
    }

    /// A refusal of the microphone, said in one line (A14); another error as it is.
    fn refused(e: JsValue) -> String {
        let name = e
            .dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.name()))
            .unwrap_or_default();
        if name == "NotAllowedError" {
            crate::texts::texts(lang()).microphone_refused.to_string()
        } else {
            map::message(e)
        }
    }

    /// One frame of the microphone: its level (dB) and the AAC frame in base64. The level
    /// comes first; the encoder gives the frame a little later, in the same order.
    pub enum MicEvent {
        Level(f32),
        Frame(String),
    }

    /// The microphone, open until this value is dropped.
    pub struct Mic {
        _samples: Closure<dyn FnMut(js_sys::Float32Array)>,
        _frame: Closure<dyn FnMut(String)>,
    }

    impl Mic {
        pub async fn open(tx: UnboundedSender<MicEvent>) -> Result<Mic, String> {
            let level_tx = tx.clone();
            let samples = Closure::<dyn FnMut(js_sys::Float32Array)>::new(
                move |pcm: js_sys::Float32Array| {
                    let level = roadtrip_core::voice::level_db(&pcm.to_vec());
                    let _ = level_tx.unbounded_send(MicEvent::Level(level));
                },
            );
            let frame = Closure::<dyn FnMut(String)>::new(move |aac: String| {
                let _ = tx.unbounded_send(MicEvent::Frame(aac));
            });
            let promise = js_open(&samples, &frame).map_err(map::message)?;
            let mic = Mic {
                _samples: samples,
                _frame: frame,
            };
            wasm_bindgen_futures::JsFuture::from(promise)
                .await
                .map_err(map::message)?;
            Ok(mic)
        }
    }

    impl Drop for Mic {
        fn drop(&mut self) {
            let _ = js_close();
        }
    }

    /// A part of a voice message of another member, at this level (0 to 1).
    pub fn play(burst: &str, phase: &str, frames: &[String], gain: f32) {
        let list = js_sys::Array::new();
        for f in frames {
            list.push(&JsValue::from_str(f));
        }
        let _ = js_play(burst, phase, list, gain);
    }

    pub fn earcon(sound: Earcon) {
        let tones: Vec<(f32, u16)> = sound.tones().iter().map(|t| (t.hz, t.ms)).collect();
        if let Ok(json) = serde_json::to_string(&tones) {
            let _ = js_earcon(&json);
        }
    }

    thread_local! {
        static HEADSET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Gives the button of the headset to `on_press`, once for the page (later calls do
    /// nothing). To call from a click: the browser plays sound only after a gesture.
    pub fn headset(on_press: impl FnMut() + 'static, on_command: impl FnMut() + 'static) {
        if HEADSET.with(|h| h.replace(true)) {
            return;
        }
        let press = Closure::<dyn FnMut()>::new(on_press);
        let command = Closure::<dyn FnMut()>::new(on_command);
        let _ = js_headset(&press, &command);
        // The page keeps the buttons until it goes away: the closures live as long.
        press.forget();
        command.forget();
    }
}

/// The voice commands: speech recognition on the device (public/commands.js, Vosk).
pub mod commands {
    use super::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = roadtripCommands, js_name = supported, catch)]
        fn js_supported() -> Result<bool, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripCommands, js_name = prepare, catch)]
        fn js_prepare(lang: &str) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = roadtripCommands, js_name = listen, catch)]
        fn js_listen(lang: &str, grammar: &str, max_ms: u32) -> Result<js_sys::Promise, JsValue>;
    }

    fn code(lang: Lang) -> &'static str {
        match lang {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    /// The browser can run the recognition (the script is a module: it may come a little
    /// after the page).
    pub fn supported() -> bool {
        js_supported().unwrap_or(false)
    }

    /// Loads the model of the language: the first time from the node, then from the
    /// browser.
    pub async fn prepare(lang: Lang) -> Result<(), String> {
        let promise = js_prepare(code(lang)).map_err(map::message)?;
        wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map(drop)
            .map_err(map::message)
    }

    /// Listens for one command among the sentences of `grammar`, at most `max_ms`; the
    /// transcript, empty when nothing was understood.
    pub async fn listen(lang: Lang, grammar: &[String], max_ms: u32) -> Result<String, String> {
        let grammar = serde_json::to_string(grammar).map_err(|e| e.to_string())?;
        let promise = js_listen(code(lang), &grammar, max_ms).map_err(map::message)?;
        let text = wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map_err(map::message)?;
        Ok(text.as_string().unwrap_or_default())
    }
}
