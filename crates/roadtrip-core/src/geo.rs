// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Distance and direction between two positions (WGS 84, spherical Earth).

use serde::{Deserialize, Serialize};

/// Mean radius of the Earth, in metres.
const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// A position: latitude and longitude in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

impl Point {
    pub const fn new(lat: f64, lon: f64) -> Self {
        Point { lat, lon }
    }

    /// Great-circle distance to `other`, in metres (haversine).
    pub fn distance_m(&self, other: &Point) -> f64 {
        let (p1, p2) = (self.lat.to_radians(), other.lat.to_radians());
        let dp = p2 - p1;
        let dl = (other.lon - self.lon).to_radians();
        let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
        2.0 * EARTH_RADIUS_M * a.sqrt().asin()
    }

    /// Initial bearing to `other`, in degrees from north, clockwise, 0 to 360.
    pub fn bearing_deg(&self, other: &Point) -> f64 {
        let (p1, p2) = (self.lat.to_radians(), other.lat.to_radians());
        let dl = (other.lon - self.lon).to_radians();
        let y = dl.sin() * p2.cos();
        let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
        normalise(y.atan2(x).to_degrees())
    }

    /// The point at `distance_m` metres from this one, on the bearing `bearing_deg`.
    pub fn moved(&self, bearing_deg: f64, distance_m: f64) -> Point {
        let d = distance_m / EARTH_RADIUS_M;
        let b = bearing_deg.to_radians();
        let p1 = self.lat.to_radians();
        let l1 = self.lon.to_radians();
        let p2 = (p1.sin() * d.cos() + p1.cos() * d.sin() * b.cos()).asin();
        let l2 = l1 + (b.sin() * d.sin() * p1.cos()).atan2(d.cos() - p1.sin() * p2.sin());
        Point::new(p2.to_degrees(), normalise_lon(l2.to_degrees()))
    }
}

/// An angle brought into 0 to 360 degrees.
pub fn normalise(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

fn normalise_lon(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// Where a point is, seen by the rider: one of eight sectors of 45 degrees around the
/// rider's direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Ahead,
    AheadRight,
    Right,
    BehindRight,
    Behind,
    BehindLeft,
    Left,
    AheadLeft,
}

impl Side {
    /// The sector of `bearing_deg` (to the point) seen from `heading_deg` (the rider's
    /// direction).
    pub fn of(bearing_deg: f64, heading_deg: f64) -> Side {
        let rel = normalise(bearing_deg - heading_deg);
        const SIDES: [Side; 8] = [
            Side::Ahead,
            Side::AheadRight,
            Side::Right,
            Side::BehindRight,
            Side::Behind,
            Side::BehindLeft,
            Side::Left,
            Side::AheadLeft,
        ];
        SIDES[(((rel + 22.5) / 45.0) as usize) % 8]
    }
}

/// Where a point is in absolute terms: one of the eight compass points, when the rider's
/// direction is not known (stopped).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compass {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Compass {
    pub fn of(bearing_deg: f64) -> Compass {
        const POINTS: [Compass; 8] = [
            Compass::North,
            Compass::NorthEast,
            Compass::East,
            Compass::SouthEast,
            Compass::South,
            Compass::SouthWest,
            Compass::West,
            Compass::NorthWest,
        ];
        POINTS[((normalise(bearing_deg) + 22.5) / 45.0) as usize % 8]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_paris_lyon() {
        let paris = Point::new(48.8566, 2.3522);
        let lyon = Point::new(45.7640, 4.8357);
        let d = paris.distance_m(&lyon);
        assert!((d - 391_500.0).abs() < 2_000.0, "{d}");
    }

    #[test]
    fn moved_then_measured() {
        let a = Point::new(45.0, 6.0);
        for bearing in [0.0, 45.0, 90.0, 200.0, 315.0] {
            let b = a.moved(bearing, 2_300.0);
            assert!((a.distance_m(&b) - 2_300.0).abs() < 0.5);
            let back = a.bearing_deg(&b);
            let diff = normalise(back - bearing).min(normalise(bearing - back));
            assert!(diff < 0.1, "{bearing} {back}");
        }
    }

    #[test]
    fn sides_relative_to_heading() {
        assert_eq!(Side::of(10.0, 0.0), Side::Ahead);
        assert_eq!(Side::of(50.0, 0.0), Side::AheadRight);
        assert_eq!(Side::of(0.0, 90.0), Side::Left);
        assert_eq!(Side::of(270.0, 90.0), Side::Behind);
        assert_eq!(Side::of(350.0, 10.0), Side::Ahead);
        assert_eq!(Compass::of(359.0), Compass::North);
        assert_eq!(Compass::of(130.0), Compass::SouthEast);
    }
}
