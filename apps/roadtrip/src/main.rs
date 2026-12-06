// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! NodusRetis Roadtrip, the app. The rules are in roadtrip-core; here are the screens and
//! the services of the device. Built for the web for now (`dx build --platform web`); the
//! native apps come with the shared B2 core.

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod demo;
#[cfg(target_arch = "wasm32")]
mod device;
#[cfg(target_arch = "wasm32")]
mod group;
#[cfg(target_arch = "wasm32")]
mod texts;

fn main() {
    #[cfg(target_arch = "wasm32")]
    dioxus::launch(app::App);
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("roadtrip: build it for the web, with `dx build --platform web`.");
}
