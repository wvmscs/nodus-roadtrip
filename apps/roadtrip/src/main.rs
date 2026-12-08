// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! NodusRetis Roadtrip, the app. The rules are in roadtrip-core; here are the screens and
//! the services of the device. One app, two engines: the web page (`dx build --platform
//! web`, served by `b2 web`) and the Android and iOS apps (`dx bundle --platform android`
//! or `--platform ios`, feature `mobile`), which carry their own B2 node (docs/android.md,
//! docs/ios.md).

mod app;
mod demo;
mod device;
mod group;
#[cfg(not(target_arch = "wasm32"))]
mod map_download;
#[cfg(not(target_arch = "wasm32"))]
mod maps;
mod texts;

fn main() {
    #[cfg(target_arch = "wasm32")]
    dioxus::launch(app::App);
    // A download the app could not end leaves a `.part` file (docs/map-download.md, M6).
    #[cfg(not(target_arch = "wasm32"))]
    maps::clean();
    #[cfg(all(not(target_arch = "wasm32"), feature = "mobile"))]
    dioxus::LaunchBuilder::new()
        .with_cfg(dioxus::mobile::Config::new().with_custom_head(device::head()))
        .launch(app::App);
    #[cfg(all(not(target_arch = "wasm32"), not(feature = "mobile")))]
    {
        // A computer runs the tests only (the screen is built in, not shown).
        let _screen = app::App;
        eprintln!("roadtrip: build it with dx, for the web or with the feature `mobile`.");
    }
}
