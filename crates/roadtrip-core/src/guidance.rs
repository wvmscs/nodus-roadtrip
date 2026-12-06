// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! « Find the others »: the spoken guidance to the members of the group and to the meeting
//! point. While riding, the direction is given relative to the rider's direction
//! (« devant à droite »); when it is not known, by the compass (« au nord-est »).

use crate::geo::{Compass, Point, Side};
use crate::Lang;

/// A place to guide to: a member or the meeting point.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The spoken name (« Paul », or the meeting point's label).
    pub name: String,
    pub point: Point,
    /// When the position was made, in ms.
    pub t_ms: u64,
}

/// The guidance to one target.
#[derive(Clone, Debug, PartialEq)]
pub struct Guidance {
    pub name: String,
    pub distance_m: f64,
    pub bearing_deg: f64,
    /// Relative to the rider's direction, when it is known.
    pub side: Option<Side>,
    /// How old the position is, in ms.
    pub age_ms: u64,
}

impl Guidance {
    pub fn to(me: Point, heading_deg: Option<f64>, target: &Target, now_ms: u64) -> Self {
        let bearing_deg = me.bearing_deg(&target.point);
        Guidance {
            name: target.name.clone(),
            distance_m: me.distance_m(&target.point),
            bearing_deg,
            side: heading_deg.map(|h| Side::of(bearing_deg, h)),
            age_ms: now_ms.saturating_sub(target.t_ms),
        }
    }

    /// The sentence to say: « Paul, 2,3 km, devant à droite ».
    pub fn phrase(&self, lang: Lang) -> String {
        let place = match self.side {
            Some(s) => side_words(lang, s),
            None => compass_words(lang, Compass::of(self.bearing_deg)),
        };
        format!(
            "{}, {}, {}",
            self.name,
            distance_words(lang, self.distance_m),
            place
        )
    }
}

/// The guidance to each target whose position is younger than `max_age_ms`, nearest
/// first.
pub fn where_are_others(
    me: Point,
    heading_deg: Option<f64>,
    targets: &[Target],
    now_ms: u64,
    max_age_ms: u64,
) -> Vec<Guidance> {
    let mut list: Vec<Guidance> = targets
        .iter()
        .map(|t| Guidance::to(me, heading_deg, t, now_ms))
        .filter(|g| g.age_ms <= max_age_ms)
        .collect();
    list.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m));
    list
}

/// « 350 m », « 2,3 km » (« 2.3 km » in English).
pub fn distance_words(lang: Lang, m: f64) -> String {
    if m < 1_000.0 {
        let rounded = ((m / 50.0).round() * 50.0).max(50.0);
        return format!("{rounded:.0} m");
    }
    let km = format!("{:.1}", m / 1_000.0);
    let km = match lang {
        Lang::Fr => km.replace('.', ","),
        Lang::En => km,
    };
    format!("{km} km")
}

fn side_words(lang: Lang, s: Side) -> &'static str {
    match (lang, s) {
        (Lang::Fr, Side::Ahead) => "devant",
        (Lang::Fr, Side::AheadRight) => "devant à droite",
        (Lang::Fr, Side::Right) => "à droite",
        (Lang::Fr, Side::BehindRight) => "derrière à droite",
        (Lang::Fr, Side::Behind) => "derrière",
        (Lang::Fr, Side::BehindLeft) => "derrière à gauche",
        (Lang::Fr, Side::Left) => "à gauche",
        (Lang::Fr, Side::AheadLeft) => "devant à gauche",
        (Lang::En, Side::Ahead) => "ahead",
        (Lang::En, Side::AheadRight) => "ahead on the right",
        (Lang::En, Side::Right) => "on the right",
        (Lang::En, Side::BehindRight) => "behind on the right",
        (Lang::En, Side::Behind) => "behind",
        (Lang::En, Side::BehindLeft) => "behind on the left",
        (Lang::En, Side::Left) => "on the left",
        (Lang::En, Side::AheadLeft) => "ahead on the left",
    }
}

fn compass_words(lang: Lang, c: Compass) -> &'static str {
    match (lang, c) {
        (Lang::Fr, Compass::North) => "au nord",
        (Lang::Fr, Compass::NorthEast) => "au nord-est",
        (Lang::Fr, Compass::East) => "à l'est",
        (Lang::Fr, Compass::SouthEast) => "au sud-est",
        (Lang::Fr, Compass::South) => "au sud",
        (Lang::Fr, Compass::SouthWest) => "au sud-ouest",
        (Lang::Fr, Compass::West) => "à l'ouest",
        (Lang::Fr, Compass::NorthWest) => "au nord-ouest",
        (Lang::En, Compass::North) => "to the north",
        (Lang::En, Compass::NorthEast) => "to the north-east",
        (Lang::En, Compass::East) => "to the east",
        (Lang::En, Compass::SouthEast) => "to the south-east",
        (Lang::En, Compass::South) => "to the south",
        (Lang::En, Compass::SouthWest) => "to the south-west",
        (Lang::En, Compass::West) => "to the west",
        (Lang::En, Compass::NorthWest) => "to the north-west",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paul_ahead_on_the_right() {
        let me = Point::new(45.0, 6.0);
        // Heading north; Paul 2.3 km at 40 degrees.
        let paul = Target {
            name: "Paul".into(),
            point: me.moved(40.0, 2_300.0),
            t_ms: 0,
        };
        let g = Guidance::to(me, Some(0.0), &paul, 10_000);
        assert_eq!(g.phrase(Lang::Fr), "Paul, 2,3 km, devant à droite");
        assert_eq!(g.phrase(Lang::En), "Paul, 2.3 km, ahead on the right");
        let stopped = Guidance::to(me, None, &paul, 10_000);
        assert_eq!(stopped.phrase(Lang::Fr), "Paul, 2,3 km, au nord-est");
    }

    #[test]
    fn nearest_first_and_old_positions_left_out() {
        let me = Point::new(45.0, 6.0);
        let t = |name: &str, d: f64, t_ms: u64| Target {
            name: name.into(),
            point: me.moved(180.0, d),
            t_ms,
        };
        let list = where_are_others(
            me,
            Some(0.0),
            &[
                t("Far", 5_000.0, 100),
                t("Near", 320.0, 100),
                t("Old", 10.0, 0),
            ],
            600_000,
            599_950,
        );
        let names: Vec<&str> = list.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Near", "Far"]);
        assert_eq!(list[0].phrase(Lang::Fr), "Near, 300 m, derrière");
    }
}
