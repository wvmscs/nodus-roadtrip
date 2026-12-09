// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! What Apple's map shows (docs/ios.md, I17): the pins of the app's `View`, the same JSON
//! as `map.js` reads. Plain Rust, so that it is tested on any computer.

/// One pin of the map.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pin {
    /// The name shown with the pin; empty for the rider.
    pub title: String,
    pub lat: f64,
    pub lon: f64,
}

/// The pins of a `View` (`{"me":…,"members":[…],"meeting":…}`), and the rider's
/// position. The order is fixed: the meeting point, the members, the rider.
pub(crate) fn pins(view: &str) -> (Vec<Pin>, Option<(f64, f64)>) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(view) else {
        return (Vec::new(), None);
    };
    let place = |v: &serde_json::Value| -> Option<Pin> {
        Some(Pin {
            title: v.get("name")?.as_str()?.to_string(),
            lat: v.get("lat")?.as_f64()?,
            lon: v.get("lon")?.as_f64()?,
        })
    };
    let mut out = Vec::new();
    out.extend(json.get("meeting").and_then(place));
    if let Some(members) = json.get("members").and_then(|m| m.as_array()) {
        out.extend(members.iter().filter_map(place));
    }
    let me = json.get("me").and_then(place);
    let at = me.as_ref().map(|p| (p.lat, p.lon));
    out.extend(me);
    (out, at)
}

/// The frame of the map view in the content of the web view's scroll view (I18): the
/// area's rectangle in the page, plus the page's scroll. The content is in CSS pixels =
/// points (zoom 1); the scroll view's insets do not move the content's coordinates.
pub(crate) fn frame(
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    scroll_x: f64,
    scroll_y: f64,
) -> (f64, f64, f64, f64) {
    (
        left + scroll_x,
        top + scroll_y,
        width.max(0.0),
        height.max(0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pins_of_a_view() {
        let view = r#"{"me":{"name":"","lat":45.9,"lon":6.1},
            "members":[{"name":"Ana","lat":45.8,"lon":6.2},{"name":"Bo","lat":45.7,"lon":6.3}],
            "meeting":{"name":"Col","lat":45.6,"lon":6.4}}"#;
        let (all, me) = pins(view);
        let titles: Vec<&str> = all.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Col", "Ana", "Bo", ""]);
        assert_eq!(me, Some((45.9, 6.1)));
        let (none, me) = pins(r#"{"me":null,"members":[],"meeting":null}"#);
        assert!(none.is_empty() && me.is_none());
        assert_eq!(pins("not json").0, Vec::new());
    }

    #[test]
    fn the_frame_follows_the_scroll() {
        assert_eq!(
            frame(0.0, 120.0, 390.0, 380.0, 0.0, 0.0),
            (0.0, 120.0, 390.0, 380.0)
        );
        // Page scrolled by 200: the area is at -80 on the screen, at 120 in the content.
        assert_eq!(
            frame(0.0, -80.0, 390.0, 380.0, 0.0, 200.0),
            (0.0, 120.0, 390.0, 380.0)
        );
        assert_eq!(frame(5.0, 5.0, -1.0, 10.0, 0.0, 0.0), (5.0, 5.0, 0.0, 10.0));
    }
}
