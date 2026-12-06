// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Riding or stopped, from the GPS.
//!
//! The speed is smoothed. The app goes to riding after [`MotionSettings::to_riding_ms`]
//! above the threshold, and to stopped after [`MotionSettings::to_stopped_ms`] below it,
//! so that a red light does not change the mode. The user can force either mode.

use serde::{Deserialize, Serialize};

use crate::geo::Point;

/// The two modes of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Sound only (unless the passenger mode is on).
    Riding,
    /// Map, messages and pictures.
    Stopped,
}

/// The settings of the change between riding and stopped.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionSettings {
    /// Speed threshold, in km/h.
    pub threshold_kmh: f64,
    /// Time above the threshold before the app goes to riding, in ms.
    pub to_riding_ms: u64,
    /// Time below the threshold before the app goes to stopped, in ms.
    pub to_stopped_ms: u64,
    /// Weight of a new speed in the smoothed speed, 0 to 1.
    pub smoothing: f64,
}

impl Default for MotionSettings {
    fn default() -> Self {
        MotionSettings {
            threshold_kmh: 10.0,
            to_riding_ms: 5_000,
            to_stopped_ms: 60_000,
            smoothing: 0.5,
        }
    }
}

/// One reading of the GPS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    /// Time of the reading, in ms.
    pub t_ms: u64,
    pub point: Point,
    /// Speed given by the GPS, in m/s; `None` when the GPS gives none.
    pub speed_mps: Option<f64>,
    /// Direction given by the GPS, in degrees; `None` when the GPS gives none.
    pub heading_deg: Option<f64>,
}

/// The state of the change between riding and stopped.
#[derive(Clone, Debug)]
pub struct Motion {
    settings: MotionSettings,
    mode: Mode,
    forced: Option<Mode>,
    speed_kmh: Option<f64>,
    heading_deg: Option<f64>,
    last: Option<Fix>,
    /// Since when the smoothed speed is on the other side of the threshold.
    other_side_since: Option<u64>,
}

impl Motion {
    /// The app starts stopped.
    pub fn new(settings: MotionSettings) -> Self {
        Motion {
            settings,
            mode: Mode::Stopped,
            forced: None,
            speed_kmh: None,
            heading_deg: None,
            last: None,
            other_side_since: None,
        }
    }

    /// The mode in force: the forced mode, if any.
    pub fn mode(&self) -> Mode {
        self.forced.unwrap_or(self.mode)
    }

    /// The smoothed speed, in km/h.
    pub fn speed_kmh(&self) -> Option<f64> {
        self.speed_kmh
    }

    /// The last known direction of the rider, in degrees.
    pub fn heading_deg(&self) -> Option<f64> {
        self.heading_deg
    }

    /// The last position.
    pub fn position(&self) -> Option<Point> {
        self.last.map(|f| f.point)
    }

    /// Forces a mode (the user's button), or gives the choice back to the GPS (`None`).
    /// Returns the new mode when it changes.
    pub fn force(&mut self, mode: Option<Mode>) -> Option<Mode> {
        let before = self.mode();
        self.forced = mode;
        (self.mode() != before).then(|| self.mode())
    }

    /// Changes the settings; the mode stays as it is.
    pub fn set_settings(&mut self, settings: MotionSettings) {
        self.settings = settings;
    }

    /// Takes a reading of the GPS. Returns the new mode when it changes.
    pub fn update(&mut self, fix: Fix) -> Option<Mode> {
        let before = self.mode();
        let measured_mps = match (fix.speed_mps, self.last) {
            (Some(s), _) => Some(s.max(0.0)),
            (None, Some(last)) if fix.t_ms > last.t_ms => {
                let dt = (fix.t_ms - last.t_ms) as f64 / 1000.0;
                Some(last.point.distance_m(&fix.point) / dt)
            }
            _ => None,
        };
        if let Some(h) = fix.heading_deg {
            self.heading_deg = Some(h);
        } else if let Some(last) = self.last {
            if last.point.distance_m(&fix.point) > 5.0 {
                self.heading_deg = Some(last.point.bearing_deg(&fix.point));
            }
        }
        if let Some(mps) = measured_mps {
            let kmh = mps * 3.6;
            let a = self.settings.smoothing.clamp(0.0, 1.0);
            self.speed_kmh = Some(match self.speed_kmh {
                Some(old) => a * kmh + (1.0 - a) * old,
                None => kmh,
            });
        }
        self.last = Some(fix);
        if let Some(speed) = self.speed_kmh {
            let above = speed > self.settings.threshold_kmh;
            let wanted = if above { Mode::Riding } else { Mode::Stopped };
            if wanted == self.mode {
                self.other_side_since = None;
            } else {
                let since = *self.other_side_since.get_or_insert(fix.t_ms);
                let wait = match wanted {
                    Mode::Riding => self.settings.to_riding_ms,
                    Mode::Stopped => self.settings.to_stopped_ms,
                };
                if fix.t_ms.saturating_sub(since) >= wait {
                    self.mode = wanted;
                    self.other_side_since = None;
                }
            }
        }
        (self.mode() != before).then(|| self.mode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(t_s: u64, kmh: f64) -> Fix {
        Fix {
            t_ms: t_s * 1000,
            point: Point::new(45.0, 6.0),
            speed_mps: Some(kmh / 3.6),
            heading_deg: None,
        }
    }

    fn run(m: &mut Motion, from: u64, to: u64, kmh: f64) -> Vec<(u64, Mode)> {
        (from..to)
            .filter_map(|t| m.update(fix(t, kmh)).map(|mode| (t, mode)))
            .collect()
    }

    #[test]
    fn red_light_keeps_riding_long_stop_does_not() {
        let mut m = Motion::new(MotionSettings::default());
        let changes = run(&mut m, 0, 20, 50.0);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].1, Mode::Riding);
        assert!(changes[0].0 >= 5 && changes[0].0 <= 7, "{changes:?}");
        // A red light of 40 s.
        assert!(run(&mut m, 20, 60, 0.0).is_empty());
        assert!(run(&mut m, 60, 80, 40.0).is_empty());
        // A stop of 2 minutes.
        let changes = run(&mut m, 80, 200, 0.0);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].1, Mode::Stopped);
    }

    #[test]
    fn the_button_wins() {
        let mut m = Motion::new(MotionSettings::default());
        assert_eq!(m.force(Some(Mode::Riding)), Some(Mode::Riding));
        assert!(run(&mut m, 0, 200, 0.0).is_empty());
        assert_eq!(m.force(None), Some(Mode::Stopped));
    }

    #[test]
    fn speed_from_positions_when_the_gps_gives_none() {
        let mut m = Motion::new(MotionSettings::default());
        let start = Point::new(45.0, 6.0);
        let mut changed = None;
        for t in 0..20u64 {
            // 15 m/s = 54 km/h, to the east.
            let f = Fix {
                t_ms: t * 1000,
                point: start.moved(90.0, 15.0 * t as f64),
                speed_mps: None,
                heading_deg: None,
            };
            changed = changed.or(m.update(f));
        }
        assert_eq!(changed, Some(Mode::Riding));
        assert!((m.speed_kmh().unwrap() - 54.0).abs() < 1.0);
        assert!((m.heading_deg().unwrap() - 90.0).abs() < 1.0);
    }
}
