// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The screens: the welcome screen (consent to the GPS, or the demo), the riding screen
//! (sound only) and the stopped screen (map, group, meeting point). The change between the
//! riding and the stopped screen follows roadtrip-core: above 10 km/h for 5 s, below for
//! 60 s; a passenger keeps the stopped screen.

use dioxus::core::Task;
use dioxus::prelude::*;
use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use roadtrip_core::motion::Mode;
use roadtrip_core::settings::Settings;
use roadtrip_core::trip::Trip;
use roadtrip_core::Lang;

use crate::demo::{Demo, DEFAULT_START};
use crate::device::{self, map, Gps, GpsEvent};
use crate::texts::{age, texts};

const SETTINGS_KEY: &str = "roadtrip.settings";

/// Where the position comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Gps,
    Demo,
}

fn load_settings() -> Settings {
    device::load(SETTINGS_KEY)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(settings: &Settings) {
    if let Ok(json) = serde_json::to_string(settings) {
        device::save(SETTINGS_KEY, &json);
    }
}

/// The data that Roadtrip gives to the group. B2 carries it to the members (app data of
/// the group); the link to the B2 node of the device comes with the shared core.
fn to_group(_data: Option<Vec<u8>>) {}

/// Follows the source of the position until the task is cancelled.
async fn run(
    source: Source,
    mut trip: Signal<Trip>,
    mut now: Signal<u64>,
    mut error: Signal<Option<String>>,
) {
    match source {
        Source::Gps => {
            let (tx, mut rx) = unbounded();
            // Dropped with the task: the browser stops following the position.
            let _gps = match Gps::start(tx) {
                Ok(gps) => gps,
                Err(e) => return error.set(Some(e)),
            };
            while let Some(event) = rx.next().await {
                match event {
                    GpsEvent::Fix(fix) => {
                        error.set(None);
                        let (_, out) = trip.write().on_fix(fix);
                        to_group(out);
                        now.set(device::now_ms());
                    }
                    GpsEvent::Error(e) => error.set(Some(e)),
                }
            }
        }
        Source::Demo => {
            let start = trip.peek().motion().position().unwrap_or(DEFAULT_START);
            let mut demo = Demo::new(start, trip.peek().settings(), device::now_ms());
            loop {
                let t = device::now_ms();
                let step = demo.step(t);
                {
                    let mut trip = trip.write();
                    let (_, out) = trip.on_fix(step.fix);
                    to_group(out);
                    for (peer, name, data) in &step.data {
                        let _ = trip.on_data(peer, name, data, true);
                    }
                }
                now.set(t);
                // The clock of the simulation: one step per second.
                gloo_timers::future::TimeoutFuture::new(1_000).await;
            }
        }
    }
}

/// The guidance, as one text to read aloud.
fn spoken_guidance(trip: &Trip, now_ms: u64, lang: Lang) -> String {
    let list = trip.guidance(now_ms);
    if list.is_empty() {
        return texts(lang).nobody.to_string();
    }
    list.iter()
        .map(|g| g.phrase(lang))
        .collect::<Vec<_>>()
        .join(". ")
}

#[component]
pub fn App() -> Element {
    let lang = use_hook(device::lang);
    let t = texts(lang);
    let trip = use_signal(|| Trip::new(load_settings()));
    let mut source = use_signal(|| None::<Source>);
    let mut task = use_signal(|| None::<Task>);
    let now = use_signal(device::now_ms);
    let error = use_signal(|| None::<String>);

    let mut start = move |s: Source| {
        source.set(Some(s));
        task.set(Some(spawn(run(s, trip, now, error))));
    };
    let stop = move |_| {
        if let Some(t) = task.take() {
            t.cancel();
        }
        source.set(None);
    };

    let screen = match source() {
        None => rsx! {
            div { class: "welcome",
                h1 { "{t.title}" }
                p { class: "lead", "{t.welcome}" }
                p { class: "consent", "{t.consent}" }
                button { class: "big", onclick: move |_| start(Source::Gps), "{t.use_gps}" }
                button { class: "quiet", onclick: move |_| start(Source::Demo), "{t.demo}" }
            }
        },
        Some(s) if trip.read().sound_only() => rsx! {
            Riding { lang, trip, now, demo: s == Source::Demo }
        },
        Some(s) => rsx! {
            Stopped { lang, trip, now, demo: s == Source::Demo, on_stop: stop }
        },
    };
    rsx! {
        div { class: "app",
            {screen}
            if let Some(e) = error() {
                p { class: "error", "{e}" }
            }
        }
    }
}

fn speed_text(trip: &Trip) -> String {
    match trip.motion().speed_kmh() {
        Some(k) => format!("{k:.0} km/h"),
        None => "– km/h".to_string(),
    }
}

/// The riding screen: big, readable at a glance, nothing to read or type.
#[component]
fn Riding(lang: Lang, trip: Signal<Trip>, now: Signal<u64>, demo: bool) -> Element {
    let t = texts(lang);
    let speed = speed_text(&trip.read());
    rsx! {
        div { class: "riding",
            div { class: "state",
                div { class: "mode", "{t.riding}" }
                div { class: "speed", "{speed}" }
                div { class: "note", "{t.sound_only}" }
                if demo {
                    div { class: "note", "{t.demo_note}" }
                }
            }
            button {
                class: "huge",
                onclick: move |_| device::speak(&spoken_guidance(&trip.read(), now(), lang), lang),
                "{t.where_others}"
            }
            PassengerButton { lang, trip }
        }
    }
}

#[component]
fn PassengerButton(lang: Lang, trip: Signal<Trip>) -> Element {
    let t = texts(lang);
    let on = trip.read().settings().passenger;
    rsx! {
        button {
            class: if on { "toggle on" } else { "toggle" },
            "aria-pressed": "{on}",
            onclick: move |_| {
                let mut settings = trip.peek().settings().clone();
                settings.passenger = !settings.passenger;
                save_settings(&settings);
                trip.write().set_settings(settings);
            },
            "{t.passenger}"
        }
    }
}

/// The stopped screen: the map, the group and the meeting point.
#[component]
fn Stopped(
    lang: Lang,
    trip: Signal<Trip>,
    now: Signal<u64>,
    demo: bool,
    on_stop: EventHandler<MouseEvent>,
) -> Element {
    let t = texts(lang);
    let mut forced = use_signal(|| None::<Mode>);
    let tr = trip.read();
    let mode = match tr.mode() {
        Mode::Riding => t.riding,
        Mode::Stopped => t.stopped,
    };
    let speed = speed_text(&tr);
    let hidden = tr.hidden();
    let guidance = tr.guidance(now());
    let silent: Vec<String> = tr
        .members()
        .iter()
        .filter(|m| m.point.is_none())
        .map(|m| m.name.clone())
        .collect();
    let unverified: Vec<String> = tr
        .members()
        .iter()
        .filter(|m| !m.verified)
        .map(|m| m.name.clone())
        .collect();
    let has_meeting = tr.meeting_point().is_some();
    let has_fix = tr.motion().position().is_some();
    drop(tr);

    let mut force = move |m: Option<Mode>| {
        forced.set(m);
        trip.write().force(m);
    };

    rsx! {
        div { class: "stopped",
            header {
                div {
                    h1 { "{t.title}" }
                    div { class: "status",
                        "{mode} · {speed}"
                        if demo {
                            " · {t.demo_note}"
                        }
                    }
                }
                div { class: "tools",
                    PassengerButton { lang, trip }
                    div { class: "segmented",
                        button {
                            class: if forced().is_none() { "on" },
                            onclick: move |_| force(None),
                            "{t.mode_auto}"
                        }
                        button {
                            class: if forced() == Some(Mode::Riding) { "on" },
                            onclick: move |_| force(Some(Mode::Riding)),
                            "{t.riding}"
                        }
                        button {
                            class: if forced() == Some(Mode::Stopped) { "on" },
                            onclick: move |_| force(Some(Mode::Stopped)),
                            "{t.stopped}"
                        }
                    }
                    button {
                        class: if hidden { "toggle on" } else { "toggle" },
                        "aria-pressed": "{hidden}",
                        onclick: move |_| {
                            let hide = !trip.peek().hidden();
                            let out = trip.write().set_hidden(hide, device::now_ms());
                            to_group(out);
                        },
                        if hidden { "{t.hidden}" } else { "{t.hide}" }
                    }
                    button { class: "quiet", onclick: move |e| on_stop.call(e), "{t.stop}" }
                }
            }
            div { class: "body",
                MapPanel { lang, trip }
                aside {
                    h2 { "{t.members}" }
                    if !has_fix {
                        p { class: "note", "{t.waiting_gps}" }
                    } else if guidance.is_empty() && silent.is_empty() {
                        p { class: "note", "{t.nobody}" }
                    }
                    ul { class: "members",
                        for g in guidance {
                            li { key: "{g.name}",
                                span { class: "phrase", "{g.phrase(lang)}" }
                                span { class: "age",
                                    "{age(lang, g.age_ms)}"
                                    if unverified.contains(&g.name) {
                                        " · {t.unverified}"
                                    }
                                }
                            }
                        }
                        for name in silent {
                            li { key: "{name}", class: "silent",
                                span { class: "phrase", "{name}" }
                                span { class: "age", "{t.position_hidden}" }
                            }
                        }
                    }
                    button {
                        class: "big",
                        onclick: move |_| device::speak(&spoken_guidance(&trip.read(), now(), lang), lang),
                        "{t.where_others}"
                    }
                    if has_meeting {
                        button {
                            class: "quiet",
                            onclick: move |_| {
                                let out = trip.write().set_meeting_point(None, "", device::now_ms());
                                to_group(out.ok());
                            },
                            "{t.meeting_cancel}"
                        }
                    } else if has_fix {
                        button {
                            class: "quiet",
                            onclick: move |_| {
                                let here = trip.peek().motion().position();
                                let out = trip.write().set_meeting_point(here, t.meeting_label, device::now_ms());
                                to_group(out.ok());
                            },
                            "{t.meeting_here}"
                        }
                    }
                }
            }
        }
    }
}

/// The offline map of the region, with the rider, the group and the meeting point.
#[component]
fn MapPanel(lang: Lang, trip: Signal<Trip>) -> Element {
    let t = texts(lang);
    let mut region = use_signal(|| None::<String>);
    let mut failure = use_signal(|| None::<String>);
    use_drop(map::close);
    use_effect(move || {
        let tr = trip.read();
        let place = |name: &str, p: roadtrip_core::geo::Point| map::Place {
            name: name.to_string(),
            lat: p.lat,
            lon: p.lon,
        };
        map::show(&map::View {
            me: tr.motion().position().map(|p| place("", p)),
            members: tr
                .members()
                .iter()
                .filter_map(|m| m.point.map(|p| place(&m.name, p)))
                .collect(),
            meeting: tr.meeting_point().map(|m| place(&m.name, m.point)),
        });
    });
    let mut opened = move |result: Result<Option<String>, String>| match result {
        Ok(name) => {
            failure.set(None);
            if name.is_some() {
                region.set(name);
            }
        }
        Err(e) => failure.set(Some(e)),
    };
    let label = region().unwrap_or_else(|| t.region_none.to_string());
    rsx! {
        section { class: "map-panel",
            div { class: "map-bar",
                span { "{t.region} : {label}" }
                input {
                    id: "region-file",
                    r#type: "file",
                    accept: ".pmtiles",
                    onchange: move |_| {
                        spawn(async move { opened(map::choose("map", "region-file").await) });
                    },
                }
            }
            if region().is_none() {
                p { class: "note", "{t.region_help}" }
            }
            if let Some(e) = failure() {
                p { class: "error", "{e}" }
            }
            div {
                id: "map",
                class: "map",
                onmounted: move |_| {
                    spawn(async move { opened(map::restore("map").await) });
                },
            }
        }
    }
}
