// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! « Télécharger la carte » in the phone app (docs/map-download.md): the rider chooses the
//! zone around them or a city, the app downloads only that zone before the ride and keeps
//! it; the map then works without a network. Screens 1 to 4 of the design.

use std::sync::atomic::{AtomicBool, Ordering};

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use roadtrip_core::extract::Zone;
use roadtrip_core::trip::Trip;
use roadtrip_core::Lang;

use crate::device::{self, map};
use crate::group;
use crate::maps::{self, Kept};
use crate::texts::texts;

/// The radii the rider can choose, in km (docs/map-download.md, section 4).
const RADII: [u32; 3] = [25, 50, 100];

/// The maps kept on the phone, newest first.
static KEPT: GlobalSignal<Vec<Kept>> = Signal::global(maps::list);

/// The download in progress: it goes on when the rider leaves the screen (screen 3).
static RUN: GlobalSignal<Option<Run>> = Signal::global(|| None);

/// `Annuler` on screen 3.
static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
struct Run {
    name: String,
    done: u64,
    total: u64,
    failure: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Map,
    Choose,
    List,
}

/// A zone centre chosen on screen 2.
#[derive(Clone, PartialEq)]
struct Centre {
    lat: f64,
    lon: f64,
    name: String,
}

fn mb(bytes: u64) -> String {
    let m = bytes as f64 / 1_000_000.0;
    if m < 10.0 {
        format!("{m:.1}")
    } else {
        format!("{m:.0}")
    }
}

/// The map part of the stopped screen, in the phone app.
#[component]
pub fn MapDownload(lang: Lang, trip: Signal<Trip>) -> Element {
    let t = texts(lang);
    let mut screen = use_signal(|| Screen::Map);
    let mut failure = use_signal(|| None::<String>);

    // The web view reads a kept map from the app: `maps/<file>`, with `Range`.
    #[cfg(feature = "mobile")]
    dioxus::mobile::use_asset_handler(maps::HANDLER, |request, responder| {
        responder.respond(maps::serve(&request))
    });

    // Opens the newest kept map, again when a download adds one.
    use_effect(move || {
        if let Some(k) = KEPT.read().first().cloned() {
            spawn(async move {
                if let Err(e) = map::open_kept("map", &k.file, &k.attribution).await {
                    failure.set(Some(e));
                }
            });
        }
    });

    let kept = KEPT.read().clone();
    let run = RUN.read().clone();
    let label = kept
        .first()
        .map(|k| k.name.clone())
        .unwrap_or_else(|| t.region_none.to_string());
    rsx! {
        div { class: "map-bar",
            span { "{t.region} : {label}" }
            if !kept.is_empty() && screen() == Screen::Map {
                button { onclick: move |_| screen.set(Screen::List), "{t.map_maps}" }
            }
            if screen() != Screen::Map {
                button { class: "quiet", onclick: move |_| screen.set(Screen::Map), "✕" }
            }
        }
        if let Some(e) = failure() {
            p { class: "error", "{e}" }
        }
        if let Some(r) = run {
            Progress { lang, run: r }
        } else if screen() == Screen::Choose {
            Choose { lang, trip, on_done: move |_| screen.set(Screen::Map) }
        } else if screen() == Screen::List || (kept.is_empty() && screen() == Screen::Map) {
            if kept.is_empty() {
                div { class: "map-sheet",
                    p { "{t.map_none}" }
                    button { class: "big", onclick: move |_| screen.set(Screen::Choose), "{t.map_download}" }
                }
            } else {
                div { class: "map-sheet",
                    h2 { "{t.map_kept}" }
                    ul { class: "kept",
                        for k in kept {
                            li { key: "{k.file}",
                                span { "{k.name} · {k.radius_km} km · {mb(k.bytes)} {t.megabytes} · {k.day}" }
                                button {
                                    class: "quiet",
                                    onclick: {
                                        let file = k.file.clone();
                                        move |_| {
                                            match maps::remove(&file) {
                                                Ok(()) => {
                                                    failure.set(None);
                                                    *KEPT.write() = maps::list();
                                                }
                                                Err(e) => failure.set(Some(e)),
                                            }
                                        }
                                    },
                                    "{t.map_remove}"
                                }
                            }
                        }
                    }
                    button { class: "big", onclick: move |_| screen.set(Screen::Choose), "{t.map_another}" }
                }
            }
        }
    }
}

/// Screen 3: the download in progress, or why it failed.
#[component]
fn Progress(lang: Lang, run: Run) -> Element {
    let t = texts(lang);
    let percent = (run.done * 100).checked_div(run.total).unwrap_or(0);
    rsx! {
        div { class: "map-sheet",
            h2 { "{t.map_progress} : {run.name}" }
            if let Some(e) = run.failure.clone() {
                p { class: "error", "{e}" }
                button { onclick: move |_| *RUN.write() = None, "✕" }
            } else {
                progress { max: "100", value: "{percent}" }
                p { "{mb(run.done)} / {mb(run.total)} {t.megabytes}" }
                p { class: "note", "{t.map_leave}" }
                button { onclick: move |_| CANCEL.store(true, Ordering::Relaxed), "{t.map_cancel}" }
            }
        }
    }
}

/// Screen 2: the zone (around me or a city), its radius and its size.
#[component]
fn Choose(lang: Lang, trip: Signal<Trip>, on_done: EventHandler<()>) -> Element {
    let t = texts(lang);
    let mut radius = use_signal(|| RADII[0]);
    let mut centre = use_signal(|| None::<Centre>);
    let mut city = use_signal(String::new);
    let mut failure = use_signal(|| None::<String>);
    let settings = trip.read().settings().clone();
    let source = settings.map_source.clone();
    let max_zoom = settings.map_max_zoom;

    // The size of the zone at the source, again when the zone changes (M4).
    let estimate = use_resource(move || {
        let source = trip.peek().settings().map_source.clone();
        let centre = centre();
        let radius = radius();
        async move {
            let (Some(source), Some(c)) = (source, centre) else {
                return None;
            };
            let tor = group::tor().await.unwrap_or(true);
            let zone = Zone::around(c.lat, c.lon, f64::from(radius));
            Some(
                maps::estimate(&source, tor, zone, max_zoom)
                    .await
                    .map(|e| (e, tor)),
            )
        }
    });

    let around = move |_| match trip.peek().motion().position() {
        Some(p) => {
            failure.set(None);
            centre.set(Some(Centre {
                lat: p.lat,
                lon: p.lon,
                name: t.map_around.to_string(),
            }));
        }
        None => failure.set(Some(t.waiting_gps.to_string())),
    };
    let find = move |_| {
        let name = city().trim().to_string();
        if name.is_empty() {
            return;
        }
        spawn(async move {
            match device::geocode(&name).await {
                Ok((lat, lon, label)) => {
                    failure.set(None);
                    centre.set(Some(Centre {
                        lat,
                        lon,
                        name: label,
                    }));
                }
                Err(e) => failure.set(Some(e)),
            }
        });
    };
    let go = move |_| {
        let (Some(source), Some(c)) = (trip.peek().settings().map_source.clone(), centre()) else {
            return;
        };
        let radius_km = radius();
        CANCEL.store(false, Ordering::Relaxed);
        *RUN.write() = Some(Run {
            name: c.name.clone(),
            done: 0,
            total: 0,
            failure: None,
        });
        spawn_forever(async move {
            let tor = group::tor().await.unwrap_or(true);
            let zone = Zone::around(c.lat, c.lon, f64::from(radius_km));
            let result = maps::download(
                &source,
                tor,
                zone,
                max_zoom,
                &c.name,
                radius_km,
                |done, total| {
                    if let Some(r) = RUN.write().as_mut() {
                        r.done = done;
                        r.total = total;
                    }
                },
                || CANCEL.load(Ordering::Relaxed),
            )
            .await;
            match result {
                Ok(_) => {
                    *KEPT.write() = maps::list();
                    *RUN.write() = None;
                }
                Err(_) if CANCEL.load(Ordering::Relaxed) => *RUN.write() = None,
                Err(e) => {
                    if let Some(r) = RUN.write().as_mut() {
                        r.failure = Some(e);
                    }
                }
            }
        });
        on_done.call(());
    };

    let size = match (source.is_some(), centre().is_some(), &*estimate.read()) {
        (false, _, _) => Some(Err(t.map_no_source.to_string())),
        (true, false, _) => None,
        (true, true, None) | (true, true, Some(None)) => Some(Ok(None)),
        (true, true, Some(Some(Err(e)))) => Some(Err(e.clone())),
        (true, true, Some(Some(Ok((e, tor))))) => Some(Ok(Some((e.bytes, e.fits, *tor)))),
    };
    let ready = matches!(size, Some(Ok(Some((_, Some(true) | None, _)))));
    rsx! {
        div { class: "map-sheet",
            h2 { "{t.map_choose}" }
            button {
                class: if centre().is_some_and(|c| c.name == t.map_around) { "toggle on" } else { "toggle" },
                onclick: around,
                "{t.map_around}"
            }
            div { class: "map-city",
                input {
                    r#type: "text",
                    placeholder: "{t.map_city}",
                    value: "{city}",
                    oninput: move |e| city.set(e.value()),
                }
                button { onclick: find, "{t.map_find}" }
            }
            if let Some(c) = centre() {
                p { "{c.name}" }
            }
            div { class: "map-radius",
                span { "{t.map_radius}" }
                div { class: "segmented",
                    for r in RADII {
                        button {
                            class: if radius() == r { "on" } else { "" },
                            onclick: move |_| radius.set(r),
                            "{r} km"
                        }
                    }
                }
            }
            if let Some(e) = failure() {
                p { class: "error", "{e}" }
            }
            match size {
                Some(Ok(None)) => rsx! { p { class: "note", "{t.map_estimating}" } },
                Some(Ok(Some((bytes, fits, tor)))) => rsx! {
                    p { "{t.map_size} : {mb(bytes)} {t.megabytes}" if tor { " · {t.map_tor}" } }
                    match fits {
                        Some(false) => rsx! { p { class: "error", "{t.map_no_space}" } },
                        None => rsx! { p { class: "note", "{t.map_space_unknown}" } },
                        Some(true) => rsx! {},
                    }
                },
                Some(Err(e)) => rsx! { p { class: "error", "{e}" } },
                None => rsx! {},
            }
            button { class: "big", disabled: !ready, onclick: go, "{t.map_go}" }
        }
    }
}
