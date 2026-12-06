// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The data that Roadtrip shares in a group. B2 carries it as the data of an app
//! (identifier [`crate::APP_ID`], 4 KiB at most) and encrypts it as the group's other
//! contents; it does not interpret it.
//!
//! Encoding: one version byte ([`VERSION`]), then the message in `postcard`. A message of
//! an unknown version is ignored, so that older apps stay quiet when the format changes.

use serde::{Deserialize, Serialize};

use crate::geo::Point;
use crate::motion::Mode;

/// Version of the format.
pub const VERSION: u8 = 1;

/// Bytes of one message, at most: the limit of B2 for the data of an app.
pub const MAX_BYTES: usize = 4 * 1024;

/// Characters of a meeting point's label, at most.
pub const MAX_LABEL: usize = 64;

/// A position in the integers that travel: degrees × 10⁷ (about 1 cm).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirePoint {
    pub lat_e7: i32,
    pub lon_e7: i32,
}

impl From<Point> for WirePoint {
    fn from(p: Point) -> Self {
        WirePoint {
            lat_e7: (p.lat * 1e7).round() as i32,
            lon_e7: (p.lon * 1e7).round() as i32,
        }
    }
}

impl From<WirePoint> for Point {
    fn from(p: WirePoint) -> Self {
        Point::new(f64::from(p.lat_e7) / 1e7, f64::from(p.lon_e7) / 1e7)
    }
}

/// One message of Roadtrip in a group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    /// The position of the sender.
    Position {
        /// When the GPS gave it, in ms since 1970 (UTC).
        t_ms: u64,
        point: WirePoint,
        /// Speed, in cm/s.
        speed_cmps: Option<u16>,
        /// Direction, in hundredths of a degree.
        heading_cdeg: Option<u16>,
        mode: Mode,
    },
    /// The sender stops sending its position: the members forget it.
    PositionHidden { t_ms: u64 },
    /// A meeting point for the whole group; `None` removes it.
    MeetingPoint {
        t_ms: u64,
        point: Option<WirePoint>,
        label: String,
    },
    /// The private exchange with one member: `to` is the peer of the member it is for;
    /// the others ignore it. The voice itself goes privately (B2's live voice to that
    /// member, end-to-end encrypted).
    Call {
        t_ms: u64,
        to: String,
        signal: Signal,
    },
}

/// A step of a private exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    /// The sender calls.
    Call,
    /// The sender takes the call.
    Answer,
    /// The sender ends the exchange, refuses or cancels the call.
    Hangup,
}

/// Why a message cannot be read or sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The version byte is not [`VERSION`].
    UnknownVersion,
    /// The bytes are not a message.
    Invalid,
    /// More than [`MAX_BYTES`], or a label longer than [`MAX_LABEL`].
    TooLarge,
}

impl Message {
    /// The bytes to give to B2 (`b2 app-data`).
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if let Message::MeetingPoint { label, .. } = self {
            if label.chars().count() > MAX_LABEL {
                return Err(WireError::TooLarge);
            }
        }
        let mut out = vec![VERSION];
        out.extend(postcard::to_allocvec(self).map_err(|_| WireError::Invalid)?);
        if out.len() > MAX_BYTES {
            return Err(WireError::TooLarge);
        }
        Ok(out)
    }

    /// The message in the bytes that B2 gave (event `app_data`).
    pub fn decode(bytes: &[u8]) -> Result<Message, WireError> {
        if bytes.len() > MAX_BYTES {
            return Err(WireError::TooLarge);
        }
        match bytes.split_first() {
            Some((&VERSION, rest)) => postcard::from_bytes(rest).map_err(|_| WireError::Invalid),
            Some(_) => Err(WireError::UnknownVersion),
            None => Err(WireError::Invalid),
        }
    }

    /// When the message was made, in ms since 1970.
    pub fn t_ms(&self) -> u64 {
        match self {
            Message::Position { t_ms, .. }
            | Message::PositionHidden { t_ms }
            | Message::MeetingPoint { t_ms, .. }
            | Message::Call { t_ms, .. } => *t_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_small_and_comes_back() {
        let m = Message::Position {
            t_ms: 1_796_000_000_000,
            point: Point::new(45.123_456_7, 6.765_432_1).into(),
            speed_cmps: Some(1_500),
            heading_cdeg: Some(9_000),
            mode: Mode::Riding,
        };
        let bytes = m.encode().unwrap();
        assert!(bytes.len() < 32, "{}", bytes.len());
        assert_eq!(Message::decode(&bytes).unwrap(), m);
        let p: Point = match m {
            Message::Position { point, .. } => point.into(),
            _ => unreachable!(),
        };
        assert!((p.lat - 45.123_456_7).abs() < 1e-7);
    }

    #[test]
    fn unknown_version_and_limits() {
        assert_eq!(Message::decode(&[2, 0]), Err(WireError::UnknownVersion));
        assert_eq!(Message::decode(&[]), Err(WireError::Invalid));
        let long = Message::MeetingPoint {
            t_ms: 0,
            point: None,
            label: "x".repeat(MAX_LABEL + 1),
        };
        assert_eq!(long.encode(), Err(WireError::TooLarge));
    }
}
