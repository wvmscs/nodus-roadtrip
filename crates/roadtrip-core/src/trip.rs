// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of one rider during a trip, without hardware or network: the readings of the
//! GPS go in, the data to share with the group comes out; the data of the other members
//! goes in, their last positions and the guidance come out. The app gives it the GPS and
//! the data that B2 receives, and sends what it returns.

use crate::geo::Point;
use crate::guidance::{where_are_others, Guidance, Target};
use crate::motion::{Fix, Mode, Motion};
use crate::settings::Settings;
use crate::wire::{Message, WireError};

/// A member of the group, as the data received from it tells.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// The member's B2 identity (fingerprint), the key of the list.
    pub peer: String,
    /// The member's nickname in B2.
    pub name: String,
    /// The last position, `None` when the member hides it.
    pub point: Option<Point>,
    /// When the last data was made, in ms.
    pub t_ms: u64,
    pub mode: Option<Mode>,
    pub speed_kmh: Option<f64>,
    /// B2 checked the signature of the last data.
    pub verified: bool,
}

/// What a received data changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Received {
    Position,
    Hidden,
    MeetingPoint,
    /// A step of a private exchange, for this rider or for another member.
    Call {
        to: String,
        signal: crate::wire::Signal,
        t_ms: u64,
    },
    /// Older than what is known of this member: ignored.
    Old,
}

/// The state of the rider during a trip.
#[derive(Clone, Debug)]
pub struct Trip {
    settings: Settings,
    motion: Motion,
    /// When the last position was sent, and in which mode.
    sent: Option<(u64, Mode)>,
    hidden: bool,
    members: Vec<Member>,
    meeting: Option<Target>,
}

impl Trip {
    pub fn new(settings: Settings) -> Self {
        Trip {
            motion: Motion::new(settings.motion),
            settings,
            sent: None,
            hidden: false,
            members: Vec::new(),
            meeting: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.motion.set_settings(settings.motion);
        self.settings = settings;
    }

    pub fn motion(&self) -> &Motion {
        &self.motion
    }

    pub fn mode(&self) -> Mode {
        self.motion.mode()
    }

    /// True when the screen shows only the riding screen (sound only).
    pub fn sound_only(&self) -> bool {
        self.settings.sound_only(self.motion.mode())
    }

    /// Forces riding or stopped (`None`: from the speed again). Returns the new mode when
    /// it changed.
    pub fn force(&mut self, mode: Option<Mode>) -> Option<Mode> {
        self.motion.force(mode)
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Hides the position from the group, or shares it again. Returns the data to send:
    /// « hidden » at once, or the position at the next reading of the GPS.
    pub fn set_hidden(&mut self, hidden: bool, now_ms: u64) -> Option<Vec<u8>> {
        if self.hidden == hidden {
            return None;
        }
        self.hidden = hidden;
        self.sent = None;
        hidden.then(|| encode(&Message::PositionHidden { t_ms: now_ms }))
    }

    /// A reading of the GPS. Returns the new mode when it changed, and the data to send to
    /// the group when a position is due.
    pub fn on_fix(&mut self, fix: Fix) -> (Option<Mode>, Option<Vec<u8>>) {
        let changed = self.motion.update(fix);
        let mode = self.motion.mode();
        if self.hidden || !self.settings.position_due(mode, self.sent, fix.t_ms) {
            return (changed, None);
        }
        self.sent = Some((fix.t_ms, mode));
        (changed, Some(self.position(fix.t_ms, fix.point)))
    }

    /// The position now, to send at once: to a member heard for the first time, who
    /// would otherwise wait for the next one (up to 5 min when stopped). `None` before the
    /// first reading of the GPS, or when the position is hidden.
    pub fn share_now(&mut self, now_ms: u64) -> Option<Vec<u8>> {
        let point = self.motion.position()?;
        if self.hidden {
            return None;
        }
        self.sent = Some((now_ms, self.motion.mode()));
        Some(self.position(now_ms, point))
    }

    fn position(&self, t_ms: u64, point: Point) -> Vec<u8> {
        let speed_kmh = self.motion.speed_kmh();
        encode(&Message::Position {
            t_ms,
            point: point.into(),
            speed_cmps: speed_kmh.map(|k| (k / 3.6 * 100.0).round().clamp(0.0, 65_535.0) as u16),
            heading_cdeg: self
                .motion
                .heading_deg()
                .map(|h| (h.rem_euclid(360.0) * 100.0).round() as u16 % 36_000),
            mode: self.motion.mode(),
        })
    }

    /// Sets the meeting point and returns the data to send (`None` for the point: the
    /// meeting point is cancelled).
    pub fn set_meeting_point(
        &mut self,
        point: Option<Point>,
        label: &str,
        now_ms: u64,
    ) -> Result<Vec<u8>, WireError> {
        let bytes = Message::MeetingPoint {
            t_ms: now_ms,
            point: point.map(Into::into),
            label: label.to_string(),
        }
        .encode()?;
        self.meeting = point.map(|point| Target {
            name: label.to_string(),
            point,
            t_ms: now_ms,
        });
        Ok(bytes)
    }

    pub fn meeting_point(&self) -> Option<&Target> {
        self.meeting.as_ref()
    }

    /// Data of Roadtrip received from a member of the group.
    pub fn on_data(
        &mut self,
        peer: &str,
        name: &str,
        bytes: &[u8],
        verified: bool,
    ) -> Result<Received, WireError> {
        let message = Message::decode(bytes)?;
        let t_ms = message.t_ms();
        if let Message::Call { to, signal, .. } = message {
            if let Some(m) = self.members.iter_mut().find(|m| m.peer == peer) {
                m.name = name.to_string();
            }
            return Ok(Received::Call { to, signal, t_ms });
        }
        let i = match self.members.iter().position(|m| m.peer == peer) {
            Some(i) => i,
            None => {
                self.members.push(Member {
                    peer: peer.to_string(),
                    name: name.to_string(),
                    point: None,
                    t_ms: 0,
                    mode: None,
                    speed_kmh: None,
                    verified,
                });
                self.members.len() - 1
            }
        };
        let member = &mut self.members[i];
        member.name = name.to_string();
        if let Message::MeetingPoint { point, label, .. } = message {
            if self.meeting.as_ref().is_some_and(|m| m.t_ms > t_ms) {
                return Ok(Received::Old);
            }
            self.meeting = point.map(|p| Target {
                name: label,
                point: p.into(),
                t_ms,
            });
            return Ok(Received::MeetingPoint);
        }
        if t_ms < member.t_ms {
            return Ok(Received::Old);
        }
        member.t_ms = t_ms;
        member.verified = verified;
        Ok(match message {
            Message::Position {
                point,
                speed_cmps,
                mode,
                ..
            } => {
                member.point = Some(point.into());
                member.mode = Some(mode);
                member.speed_kmh = speed_cmps.map(|c| f64::from(c) / 100.0 * 3.6);
                Received::Position
            }
            _ => {
                member.point = None;
                member.mode = None;
                member.speed_kmh = None;
                Received::Hidden
            }
        })
    }

    /// The members of the group, in the order they were first heard.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// « Where are the others »: the guidance to the members whose position is recent
    /// enough, nearest first, then to the meeting point. Empty before the first reading of
    /// the GPS.
    pub fn guidance(&self, now_ms: u64) -> Vec<Guidance> {
        let Some(me) = self.motion.position() else {
            return Vec::new();
        };
        let targets: Vec<Target> = self
            .members
            .iter()
            .filter_map(|m| {
                m.point.map(|point| Target {
                    name: m.name.clone(),
                    point,
                    t_ms: m.t_ms,
                })
            })
            .collect();
        let max_age_ms = u64::from(self.settings.position_max_age_s) * 1000;
        let heading = self.motion.heading_deg();
        let mut list = where_are_others(me, heading, &targets, now_ms, max_age_ms);
        if let Some(meeting) = &self.meeting {
            list.push(Guidance::to(me, heading, meeting, now_ms));
        }
        list
    }
}

fn encode(m: &Message) -> Vec<u8> {
    // The messages made here have no label and always fit.
    m.encode().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Point = Point {
        lat: 45.0,
        lon: 6.0,
    };

    fn fix(t_s: u64, point: Point, kmh: f64) -> Fix {
        Fix {
            t_ms: t_s * 1000,
            point,
            speed_mps: Some(kmh / 3.6),
            heading_deg: (kmh > 0.0).then_some(0.0),
        }
    }

    #[test]
    fn positions_go_out_at_the_rate_of_the_mode() {
        let mut trip = Trip::new(Settings::default());
        let (_, first) = trip.on_fix(fix(0, START, 0.0));
        assert!(first.is_some(), "the first reading is shared");
        assert!(trip.on_fix(fix(10, START, 0.0)).1.is_none());
        // Riding after 5 s above 10 km/h: the change of mode sends at once.
        let mut sent_at = Vec::new();
        for t in 20..=60 {
            let (changed, out) =
                trip.on_fix(fix(t, START.moved(0.0, (t - 20) as f64 * 20.0), 72.0));
            if changed.is_some() {
                assert_eq!(changed, Some(Mode::Riding));
            }
            if out.is_some() {
                sent_at.push(t);
            }
        }
        assert_eq!(trip.mode(), Mode::Riding);
        assert_eq!(sent_at.len(), 2, "{sent_at:?}");
        assert_eq!(sent_at[1] - sent_at[0], 30);
    }

    #[test]
    fn members_guidance_and_hidden_position() {
        let mut me = Trip::new(Settings::default());
        let mut paul = Trip::new(Settings::default());
        me.on_fix(fix(0, START, 0.0));
        let (_, data) = paul.on_fix(fix(0, START.moved(90.0, 2_300.0), 0.0));
        assert_eq!(
            me.on_data("p", "Paul", &data.unwrap(), true),
            Ok(Received::Position)
        );
        let g = me.guidance(1_000);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].phrase(crate::Lang::Fr), "Paul, 2,3 km, à l'est");

        let hidden = paul.set_hidden(true, 2_000).unwrap();
        assert!(
            paul.on_fix(fix(3, START, 0.0)).1.is_none(),
            "nothing while hidden"
        );
        assert_eq!(me.on_data("p", "Paul", &hidden, true), Ok(Received::Hidden));
        assert!(me.guidance(3_000).is_empty());
        assert_eq!(me.members()[0].point, None);

        // An older position, received late, does not undo « hidden ».
        let old = Message::Position {
            t_ms: 500,
            point: START.into(),
            speed_cmps: None,
            heading_cdeg: None,
            mode: Mode::Stopped,
        }
        .encode()
        .unwrap();
        assert_eq!(me.on_data("p", "Paul", &old, true), Ok(Received::Old));
        assert!(me.on_data("p", "Paul", &[9, 9], true).is_err());
    }

    #[test]
    fn share_now_gives_the_position_unless_hidden() {
        let mut me = Trip::new(Settings::default());
        assert!(me.share_now(0).is_none(), "no position yet");
        me.on_fix(fix(0, START, 0.0));
        let data = me.share_now(5_000).unwrap();
        assert!(matches!(
            Message::decode(&data),
            Ok(Message::Position { t_ms: 5_000, .. })
        ));
        me.set_hidden(true, 6_000);
        assert!(me.share_now(7_000).is_none());
    }

    #[test]
    fn meeting_point_is_shared_and_guided_to() {
        let mut me = Trip::new(Settings::default());
        let mut lea = Trip::new(Settings::default());
        let place = START.moved(0.0, 800.0);
        let data = lea.set_meeting_point(Some(place), "Col", 1_000).unwrap();
        me.on_fix(fix(2, START, 0.0));
        assert_eq!(
            me.on_data("l", "Léa", &data, true),
            Ok(Received::MeetingPoint)
        );
        let g = me.guidance(3_000);
        assert_eq!(
            g.last().unwrap().phrase(crate::Lang::Fr),
            "Col, 800 m, au nord"
        );
        let cancel = lea.set_meeting_point(None, "", 4_000).unwrap();
        me.on_data("l", "Léa", &cancel, true).unwrap();
        assert!(me.meeting_point().is_none());
    }
}
