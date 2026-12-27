// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The phone's services of Roadtrip on iOS (docs/ios.md): Apple's frameworks, called from
//! Rust through `objc2`, as `b2-ios-services` does for the NodusRetis app. They are the
//! same services as Roadtrip's Kotlin on Android (`apps/roadtrip/android`): the position
//! (Core Location), the microphone and the AAC-LC codec (AVFAudio), the playback with the
//! Bluetooth headset, the phone's voice (`AVSpeechSynthesizer`), the speech recognition on
//! the device (Speech) and the headset buttons (Media Player).
//!
//! The app gives its receivers once ([`attach`]); every function may be called from any
//! thread: the work runs on the main thread, as iOS asks. A function that answers later
//! returns an empty text when it started, otherwise the reason; its result comes through
//! [`Events::answer`].
//!
//! The services build for iOS only; `cargo check --target aarch64-apple-ios` checks them
//! on Linux, without Apple's SDK. The functions the app calls exist on every system (they
//! do nothing outside iOS), so that the app's calls are checked on any computer.

#[cfg(target_os = "ios")]
mod audio;
mod device;
#[cfg(target_os = "ios")]
mod geocode;
#[cfg(target_os = "ios")]
mod headset;
#[cfg(target_os = "ios")]
mod location;
#[cfg(target_os = "ios")]
mod map;
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
mod pins;
#[cfg(target_os = "ios")]
mod speech;
#[cfg(target_os = "ios")]
mod voice;

pub use device::*;

/// The reasons that the app turns into a line for the user (A14, I8).
pub mod reason {
    pub const LOCATION_REFUSED: &str = "location-refused";
    /// The city typed was not found (or the geocoder could not be reached).
    pub const PLACE_NOT_FOUND: &str = "place-not-found";
    /// The web view of dioxus is not found: no map (docs/ios.md, I21).
    pub const WEB_VIEW_NOT_FOUND: &str = "web-view-not-found";
    pub const MICROPHONE_REFUSED: &str = "microphone-refused";
    pub const SPEECH_REFUSED: &str = "speech-refused";
    /// The phone cannot recognise the language on the device (I12).
    pub const SPEECH_UNAVAILABLE: &str = "speech-unavailable";
}

/// Where the phone's events go: the app's receivers.
pub trait Events: Send + Sync + 'static {
    /// A position; `speed` in m/s and `heading` in degrees when known.
    fn fix(&self, t_ms: u64, lat: f64, lon: f64, speed: Option<f64>, heading: Option<f64>);
    /// The position cannot be followed: a reason of [`reason`] or the system's text.
    fn gps_error(&self, why: &str);
    /// One frame of the microphone (-1 to 1), before its AAC frame.
    fn samples(&self, pcm: &[f32]);
    /// One raw AAC-LC frame of the microphone.
    fn frame(&self, aac: &[u8]);
    /// A button of the headset: `command` for next or previous track, otherwise play or
    /// pause.
    fn headset(&self, command: bool);
    /// The end of a function that answers later (its name, as the app calls it).
    fn answer(&self, method: &str, result: Result<String, String>);
}
