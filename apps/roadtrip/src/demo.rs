// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The demo: a convoy on a synthetic route, from a start point. The rider of this device
//! is one of the convoy. Each other rider runs its own [`Trip`] and gives its data to this
//! device, as B2 carries it in the group. No real track is used.

use roadtrip_core::geo::Point;
use roadtrip_core::motion::Fix;
use roadtrip_core::settings::Settings;
use roadtrip_core::sim::{Leg, Route};
use roadtrip_core::trip::Trip;

/// Where the demo starts when the device gives no position.
pub const DEFAULT_START: Point = Point {
    lat: 45.899,
    lon: 6.129,
};

struct Other {
    peer: String,
    name: String,
    delay_s: f64,
    trip: Trip,
}

pub struct Demo {
    route: Route,
    start_ms: u64,
    my_delay_s: f64,
    others: Vec<Other>,
}

/// One second of the demo: the GPS reading of this device, and the data that the other
/// riders send to the group (peer, name, data).
pub struct Step {
    pub fix: Fix,
    pub data: Vec<(String, String, Vec<u8>)>,
}

fn leg(heading_deg: f64, speed_kmh: f64, duration_s: u32) -> Leg {
    Leg {
        heading_deg,
        speed_kmh,
        duration_s,
    }
}

impl Demo {
    pub fn new(start: Point, settings: &Settings, now_ms: u64) -> Self {
        let route = Route {
            start,
            legs: vec![
                leg(0.0, 0.0, 15),
                leg(20.0, 50.0, 60),
                leg(60.0, 80.0, 240),
                leg(110.0, 90.0, 300),
                // A break: the screens change to « stopped » after one minute.
                leg(0.0, 0.0, 120),
                leg(200.0, 70.0, 240),
                leg(250.0, 80.0, 300),
            ],
        };
        let other = |peer: &str, name: &str, delay_s: f64| Other {
            peer: peer.to_string(),
            name: name.to_string(),
            delay_s,
            trip: Trip::new(settings.clone()),
        };
        Demo {
            route,
            start_ms: now_ms,
            my_delay_s: 30.0,
            others: vec![
                other("demo-paul", "Paul", 0.0),
                other("demo-lea", "Léa", 90.0),
            ],
        }
    }

    fn fix(&self, delay_s: f64, now_ms: u64) -> Fix {
        let t_s = now_ms.saturating_sub(self.start_ms) as f64 / 1000.0 - delay_s;
        let (point, kmh, heading_deg) = self.route.at(t_s);
        Fix {
            t_ms: now_ms,
            point,
            speed_mps: Some(kmh / 3.6),
            heading_deg,
        }
    }

    pub fn step(&mut self, now_ms: u64) -> Step {
        let fix = self.fix(self.my_delay_s, now_ms);
        let mut data = Vec::new();
        for i in 0..self.others.len() {
            let f = self.fix(self.others[i].delay_s, now_ms);
            let o = &mut self.others[i];
            if let (_, Some(bytes)) = o.trip.on_fix(f) {
                data.push((o.peer.clone(), o.name.clone(), bytes));
            }
        }
        Step { fix, data }
    }
}
