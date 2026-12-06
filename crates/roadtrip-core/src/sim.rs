// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! A convoy on a synthetic route, to test the rules together without a device: the change
//! between riding and stopped of each rider, the Bluetooth links that come and go with the
//! distance, the positions sent to the group and the spoken guidance. No real track is
//! used: the routes are made here.

use crate::geo::Point;
use crate::guidance::{where_are_others, Guidance, Target};
use crate::motion::{Fix, Mode, Motion};
use crate::settings::Settings;
use crate::wire::Message;

/// One part of a route: a direction, a speed and a duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub heading_deg: f64,
    /// 0 for a stop (a red light, a break).
    pub speed_kmh: f64,
    pub duration_s: u32,
}

/// A synthetic route, ridden by every rider of the convoy.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub start: Point,
    pub legs: Vec<Leg>,
}

impl Route {
    /// Total duration, in seconds.
    pub fn duration_s(&self) -> u32 {
        self.legs.iter().map(|l| l.duration_s).sum()
    }

    /// Where a rider is `t_s` seconds after leaving, with the speed (km/h) and direction.
    /// Before the departure and after the end, the rider is stopped.
    pub fn at(&self, t_s: f64) -> (Point, f64, Option<f64>) {
        let mut p = self.start;
        let mut left = t_s;
        if left <= 0.0 {
            return (p, 0.0, None);
        }
        for leg in &self.legs {
            let d = f64::from(leg.duration_s);
            let ride = left.min(d);
            p = p.moved(leg.heading_deg, leg.speed_kmh / 3.6 * ride);
            if left <= d {
                let heading = (leg.speed_kmh > 0.0).then_some(leg.heading_deg);
                return (p, leg.speed_kmh, heading);
            }
            left -= d;
        }
        (p, 0.0, None)
    }
}

/// One rider: a name and a delay after the head of the convoy.
#[derive(Clone, Debug, PartialEq)]
pub struct Rider {
    pub name: String,
    pub delay_s: u32,
}

/// What happened during a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// (time in s, rider, new mode).
    pub modes: Vec<(u32, usize, Mode)>,
    /// (time in s, rider a, rider b, link up).
    pub links: Vec<(u32, usize, usize, bool)>,
    /// Positions sent by each rider.
    pub positions: Vec<u32>,
    /// Bytes given to B2 by all the riders.
    pub bytes: usize,
    /// (time in s, guidance from the last rider to the others), each time the last rider
    /// asks « where are the others », every `ask_every_s`.
    pub guidance: Vec<(u32, Vec<Guidance>)>,
}

/// A convoy on a route.
#[derive(Clone, Debug)]
pub struct Convoy {
    pub route: Route,
    pub riders: Vec<Rider>,
    /// Bluetooth range between two motorcycles, in metres (an assumption to measure).
    pub bluetooth_range_m: f64,
    pub settings: Settings,
}

impl Convoy {
    /// Runs the convoy second by second, from the departure of the head to the arrival of
    /// the last rider plus `extra_s`. The last rider asks for the guidance every
    /// `ask_every_s` seconds (0: never).
    pub fn run(&self, extra_s: u32, ask_every_s: u32) -> Report {
        let n = self.riders.len();
        let last_delay = self.riders.iter().map(|r| r.delay_s).max().unwrap_or(0);
        let end = self.route.duration_s() + last_delay + extra_s;
        let mut motion: Vec<Motion> = (0..n).map(|_| Motion::new(self.settings.motion)).collect();
        let mut sent: Vec<Option<(u64, Mode)>> = vec![None; n];
        let mut known: Vec<Option<Target>> = vec![None; n];
        let mut links = vec![vec![false; n]; n];
        let mut report = Report {
            positions: vec![0; n],
            ..Report::default()
        };
        for t in 0..=end {
            let t_ms = u64::from(t) * 1000;
            let mut points = Vec::with_capacity(n);
            for (i, r) in self.riders.iter().enumerate() {
                let (point, kmh, heading) = self.route.at(f64::from(t) - f64::from(r.delay_s));
                points.push(point);
                let fix = Fix {
                    t_ms,
                    point,
                    speed_mps: Some(kmh / 3.6),
                    heading_deg: heading,
                };
                if let Some(mode) = motion[i].update(fix) {
                    report.modes.push((t, i, mode));
                }
                let mode = motion[i].mode();
                if self.settings.position_due(mode, sent[i], t_ms) {
                    let m = Message::Position {
                        t_ms,
                        point: point.into(),
                        speed_cmps: Some((kmh / 3.6 * 100.0).round() as u16),
                        heading_cdeg: heading.map(|h| (h * 100.0).round() as u16),
                        mode,
                    };
                    let bytes = m.encode().expect("a position fits");
                    report.bytes += bytes.len();
                    report.positions[i] += 1;
                    sent[i] = Some((t_ms, mode));
                    // Every member reads it (through B2, which the convoy does not model).
                    if let Ok(Message::Position { point, t_ms, .. }) = Message::decode(&bytes) {
                        known[i] = Some(Target {
                            name: r.name.clone(),
                            point: point.into(),
                            t_ms,
                        });
                    }
                }
            }
            for a in 0..n {
                for b in a + 1..n {
                    let up = points[a].distance_m(&points[b]) <= self.bluetooth_range_m;
                    if up != links[a][b] {
                        links[a][b] = up;
                        report.links.push((t, a, b, up));
                    }
                }
            }
            if ask_every_s > 0 && t % ask_every_s == 0 && n > 1 {
                let me = n - 1;
                let others: Vec<Target> = known[..me].iter().flatten().cloned().collect();
                let max_age = u64::from(self.settings.position_max_age_s) * 1000;
                report.guidance.push((
                    t,
                    where_are_others(
                        points[me],
                        motion[me]
                            .heading_deg()
                            .filter(|_| motion[me].mode() == Mode::Riding),
                        &others,
                        t_ms,
                        max_age,
                    ),
                ));
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Side;
    use crate::Lang;

    /// A break, 3 min at 50 km/h to the north, a red light of 40 s, 3 min at 90 km/h to
    /// the north-east, then the arrival.
    fn route() -> Route {
        Route {
            start: Point::new(45.0, 6.0),
            legs: vec![
                Leg {
                    heading_deg: 0.0,
                    speed_kmh: 50.0,
                    duration_s: 180,
                },
                Leg {
                    heading_deg: 0.0,
                    speed_kmh: 0.0,
                    duration_s: 40,
                },
                Leg {
                    heading_deg: 45.0,
                    speed_kmh: 90.0,
                    duration_s: 180,
                },
            ],
        }
    }

    fn convoy() -> Convoy {
        Convoy {
            route: route(),
            riders: vec![
                Rider {
                    name: "Anne".into(),
                    delay_s: 0,
                },
                Rider {
                    name: "Bruno".into(),
                    delay_s: 3,
                },
                Rider {
                    name: "Chloé".into(),
                    delay_s: 30,
                },
            ],
            bluetooth_range_m: 100.0,
            settings: Settings::default(),
        }
    }

    #[test]
    fn each_rider_rides_once_and_stops_once() {
        let r = convoy().run(120, 0);
        for i in 0..3 {
            let modes: Vec<Mode> = r
                .modes
                .iter()
                .filter(|(_, who, _)| *who == i)
                .map(|(_, _, m)| *m)
                .collect();
            assert_eq!(modes, [Mode::Riding, Mode::Stopped], "rider {i}");
        }
    }

    #[test]
    fn bluetooth_links_follow_the_distance() {
        let r = convoy().run(120, 0);
        // Anne and Bruno, 3 s apart (42 m at 50 km/h, 75 m at 90 km/h): always linked.
        let ab: Vec<_> = r.links.iter().filter(|l| l.1 == 0 && l.2 == 1).collect();
        assert_eq!(ab.len(), 1, "{ab:?}");
        assert!(ab[0].3);
        // Anne and Chloé, 30 s apart: linked at the start and at the arrival only.
        let ac: Vec<bool> = r
            .links
            .iter()
            .filter(|l| l.1 == 0 && l.2 == 2)
            .map(|l| l.3)
            .collect();
        assert_eq!(ac.first(), Some(&true));
        assert_eq!(ac.last(), Some(&true));
        assert!(ac.contains(&false));
    }

    #[test]
    fn positions_are_few_and_small() {
        let c = convoy();
        let r = c.run(120, 0);
        // About 400 s of riding at one position every 30 s, plus the mode changes and the
        // stops (one every 300 s).
        for (i, n) in r.positions.iter().enumerate() {
            assert!((10..=25).contains(n), "rider {i}: {n}");
        }
        assert!(r.bytes < 3 * 25 * 32, "{}", r.bytes);
    }

    #[test]
    fn the_last_rider_hears_where_the_others_are() {
        let r = convoy().run(120, 60);
        // At 300 s, all ride on the second leg, to the north-east; Chloé is 30 s behind.
        let (_, g) = r.guidance.iter().find(|(t, _)| *t == 300).unwrap();
        // The positions are those last sent (every 30 s): both are ahead of her.
        assert_eq!(g.len(), 2);
        for x in g {
            assert_eq!(x.side, Some(Side::Ahead), "{x:?}");
            assert!(
                x.phrase(Lang::Fr).ends_with(" m, devant"),
                "{}",
                x.phrase(Lang::Fr)
            );
        }
        assert!(g[1].distance_m >= g[0].distance_m);
    }
}
