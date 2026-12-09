// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! NodusRetis Roadtrip, the app. The rules are in roadtrip-core; here are the screens and
//! the services of the device. One app, two engines: the web page (`dx build --platform
//! web`, served by `b2 web`) and the Android and iOS apps (`dx bundle --platform android`
//! or `--platform ios`, feature `mobile`), which carry their own B2 node (docs/android.md,
//! docs/ios.md).

// On iOS the map is Apple's (docs/ios.md, I16): the screens and services of the map
// download, written for Android, are not called there.
#![cfg_attr(any(target_os = "ios", roadtrip_check_ios), allow(dead_code))]

mod app;
mod demo;
mod device;
mod group;
// The zone downloaded in the app: Android (docs/map-download.md); iOS shows Apple's map.
#[cfg(not(any(target_arch = "wasm32", target_os = "ios", roadtrip_check_ios)))]
mod map_download;
#[cfg(not(any(target_arch = "wasm32", target_os = "ios", roadtrip_check_ios)))]
mod maps;
mod texts;

fn main() {
    #[cfg(target_arch = "wasm32")]
    dioxus::launch(app::App);
    // A download the app could not end leaves a `.part` file (docs/map-download.md, M6).
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", roadtrip_check_ios)))]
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

/// On iOS, Apple's map is a native view over the page's map area: no element of the page
/// may show over it (docs/ios.md, I20). The page's own files (styles, scripts, screens)
/// put no element at a fixed or absolute place, but the markers of `map.js` (not used on
/// iOS). The vendored libraries (MapLibre, Vosk) are not read: MapLibre draws in its own
/// map only, which iOS does not make, and Vosk has no element.
#[cfg(test)]
mod no_overlay {
    use std::path::Path;

    fn placed(text: &str) -> Vec<String> {
        text.lines()
            .filter(|l| {
                let l = l.replace(' ', "");
                [
                    "position:fixed",
                    "position:absolute",
                    "position=\"fixed\"",
                    "position=\"absolute\"",
                    "position='fixed'",
                    "position='absolute'",
                ]
                .iter()
                .any(|p| l.contains(p))
            })
            .map(str::to_string)
            .collect()
    }

    fn files(dir: &Path, ext: &str, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, ext, out);
            } else if p.extension().is_some_and(|x| x == ext) {
                out.push(p);
            }
        }
    }

    #[test]
    fn no_element_of_the_page_over_the_map() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let css = std::fs::read_to_string(root.join("public/style.css")).unwrap();
        for line in placed(&css) {
            assert!(
                line.trim_start().starts_with(".marker"),
                "style.css: {line}"
            );
        }
        for js in ["commands.js", "voice.js"] {
            let text = std::fs::read_to_string(root.join("public").join(js)).unwrap();
            assert_eq!(placed(&text), Vec::<String>::new(), "{js}");
        }
        let mut rs = Vec::new();
        files(&root.join("src"), "rs", &mut rs);
        for f in rs {
            if f.ends_with("main.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            assert_eq!(placed(&text), Vec::<String>::new(), "{}", f.display());
        }
    }
}
