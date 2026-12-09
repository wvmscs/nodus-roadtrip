// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The functions the app calls, and the main thread where they run. They exist on every
//! system, so that the app's calls are checked on any computer; their work is done on iOS
//! only, elsewhere they do nothing.

use std::sync::OnceLock;

#[cfg(target_os = "ios")]
use dispatch2::DispatchQueue;
#[cfg(target_os = "ios")]
use objc2::MainThreadMarker;

#[cfg(target_os = "ios")]
use crate::headset as buttons;
use crate::Events;
#[cfg(target_os = "ios")]
use crate::{audio, location, map, speech, voice};

static EVENTS: OnceLock<Box<dyn Events>> = OnceLock::new();

/// Gives the app's receivers, once, before any other call.
pub fn attach(events: Box<dyn Events>) {
    let _ = EVENTS.set(events);
}

/// The app's receivers (none before [`attach`]).
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub(crate) fn events() -> Option<&'static dyn Events> {
    EVENTS.get().map(|e| e.as_ref())
}

/// Runs `f` on the main thread: at once when called there, otherwise soon after.
#[cfg(target_os = "ios")]
pub(crate) fn on_main(f: impl FnOnce(MainThreadMarker) + Send + 'static) {
    if let Some(mtm) = MainThreadMarker::new() {
        f(mtm);
    } else {
        DispatchQueue::main().exec_async(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                f(mtm);
            }
        });
    }
}

/// Answers `method` with `result` (from any thread).
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub(crate) fn answer(method: &str, result: Result<String, String>) {
    if let Some(e) = events() {
        e.answer(method, result);
    }
}

/// What a function that answers later returns: an empty text when it started, otherwise
/// the reason.
fn started() -> String {
    if cfg!(target_os = "ios") {
        String::new()
    } else {
        "not available on this system".into()
    }
}

/// The language of the phone, as a tag (« fr-FR »).
pub fn lang() -> String {
    #[cfg(target_os = "ios")]
    return voice::lang();
    #[cfg(not(target_os = "ios"))]
    String::new()
}

/// Reads `text` aloud in the language `tag`, after cutting what was being read.
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn speak(text: &str, tag: &str) {
    #[cfg(target_os = "ios")]
    {
        let (text, tag) = (text.to_string(), tag.to_string());
        on_main(move |mtm| voice::speak(mtm, &text, &tag));
    }
}

/// Follows the position (iOS asks the user the first time), also with the screen locked.
pub fn gps_start() {
    #[cfg(target_os = "ios")]
    on_main(location::start);
}

pub fn gps_stop() {
    #[cfg(target_os = "ios")]
    on_main(location::stop);
}

/// Asks for the microphone; answers `micPrepare` with the name of the Bluetooth headset
/// when one is connected (otherwise an empty name).
pub fn mic_prepare() -> String {
    #[cfg(target_os = "ios")]
    on_main(audio::prepare);
    started()
}

/// Opens the microphone for the voice: each frame to [`Events::samples`], then its AAC
/// frame to [`Events::frame`]. Answers `micOpen`.
pub fn mic_open() -> String {
    #[cfg(target_os = "ios")]
    on_main(audio::open_voice);
    started()
}

pub fn mic_close() {
    #[cfg(target_os = "ios")]
    on_main(audio::close_voice);
}

/// A part of a voice message of another member: its `phase` (`started`, `frames`,
/// `ended`, `canceled`), its raw AAC frames, at the level `gain` (0 to 1).
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn play(burst: &str, phase: &str, frames: Vec<Vec<u8>>, gain: f32) {
    #[cfg(target_os = "ios")]
    {
        let (burst, phase) = (burst.to_string(), phase.to_string());
        on_main(move |mtm| audio::play(mtm, &burst, &phase, frames, gain));
    }
}

/// A short sound: (Hz, ms) one after the other; 0 Hz is a pause.
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn earcon(tones: Vec<(f32, u16)>) {
    #[cfg(target_os = "ios")]
    on_main(move |mtm| audio::earcon(mtm, &tones));
}

/// Gives the headset's buttons to the app, once.
pub fn headset() {
    #[cfg(target_os = "ios")]
    on_main(buttons::start);
}

/// Checks that the phone may recognise `tag` on the device, and asks the user the first
/// time. Answers `commandsPrepare`.
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn commands_prepare(tag: &str) -> String {
    #[cfg(target_os = "ios")]
    {
        let tag = tag.to_string();
        on_main(move |mtm| speech::prepare(mtm, &tag));
    }
    started()
}

/// Finds the place of a city typed by the rider (M9); answers `geocode` with
/// « {"lat":…,"lon":…,"label":"…"} ».
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn geocode(name: &str) -> String {
    #[cfg(target_os = "ios")]
    {
        let name = name.to_string();
        on_main(move |mtm| crate::geocode::find(mtm, &name));
    }
    started()
}

/// Listens for one command, at most `max_ms`; `sentences` makes them more likely. Answers
/// `commandsListen` with the transcript (empty when nothing was heard).
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn commands_listen(tag: &str, sentences: Vec<String>, max_ms: u32) -> String {
    #[cfg(target_os = "ios")]
    {
        let tag = tag.to_string();
        on_main(move |mtm| speech::listen(mtm, &tag, sentences, max_ms));
    }
    started()
}

/// Puts Apple's map over the page's map area (docs/ios.md, I18): `area` = left, top,
/// width, height of the area in the page, then the page's scroll x and y. Answers
/// `mapOpen` (empty, or a reason); called again, it moves the map.
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn map_open(area: [f64; 6]) -> String {
    #[cfg(target_os = "ios")]
    on_main(move |mtm| answer("mapOpen", map::open(mtm, area).map(|()| String::new())));
    started()
}

/// Shows the app's `View` (JSON) on Apple's map (I17).
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
pub fn map_show(view: &str) {
    #[cfg(target_os = "ios")]
    {
        let view = view.to_string();
        on_main(move |_| map::show(&view));
    }
}

/// Takes Apple's map away.
pub fn map_close() {
    #[cfg(target_os = "ios")]
    on_main(|_| map::close());
}
