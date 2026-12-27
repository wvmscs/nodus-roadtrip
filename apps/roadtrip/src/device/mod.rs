// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The services of the device: the clock, the language, the GPS, the voice that reads the
//! guidance, the storage of the settings, the map (MapLibre with a region file,
//! public/map.js), the sound and the voice commands. One set of functions, two engines:
//! the browser's services ([`web`]) and the phone's ([`native`], Android's own services
//! in `android/MainActivity.kt`, reached through JNI).

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;

/// What the map shows, the same on both engines.
pub mod view {
    /// One place on the map.
    #[derive(serde::Serialize)]
    pub struct Place {
        pub name: String,
        pub lat: f64,
        pub lon: f64,
    }

    /// What the map shows: the rider, the members of the group, the meeting point.
    #[derive(serde::Serialize)]
    pub struct View {
        pub me: Option<Place>,
        pub members: Vec<Place>,
        pub meeting: Option<Place>,
    }
}

/// The settings of the voice on the air, as the device's encoder and decoder take them:
/// one source, `roadtrip_core::voice::air`.
pub fn air_json() -> String {
    use base64::Engine;
    use roadtrip_core::voice::air;
    serde_json::json!({
        "webCodec": air::WEB_CODEC,
        "androidMime": air::ANDROID_MIME,
        "sampleRate": air::SAMPLE_RATE,
        "channels": air::CHANNELS,
        "bitRate": air::BIT_RATE,
        "frameSamples": air::FRAME_SAMPLES,
        "asc": base64::engine::general_purpose::STANDARD.encode(air::audio_specific_config()),
    })
    .to_string()
}
