// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules of NodusRetis Roadtrip, without hardware, network or interface.
//!
//! - [`geo`]: distance and direction between two positions, relative to the rider's
//!   direction.
//! - [`motion`]: riding or stopped, from the GPS speed, with a hysteresis.
//! - [`command`]: the closed list of voice commands, read from a transcript, and the
//!   choice of a spoken name.
//! - [`guidance`]: the spoken guidance « find the others ».
//! - [`wire`]: the data that Roadtrip shares in a group, carried by B2 as the data of an
//!   app (identifier [`APP_ID`]).
//! - [`settings`]: the settings and their default values.
//! - [`sim`]: a convoy on synthetic tracks, to test the rules together.
//! - [`voice`]: when the microphone sends to the group (push to talk, open intercom),
//!   and the sounds heard by the rider.
//! - [`announce`]: a text of the group while riding: a sound, or read aloud; the texts
//!   kept for the stop.
//! - [`extract`]: the map of a zone, taken from a PMTiles archive of the world.
//! - [`exchange`]: the private exchange with one member, and the way back to the group.
//! - [`trip`]: the state of one rider during a trip: GPS readings and data of the group
//!   in, data to share and guidance out.

pub mod announce;
pub mod command;
pub mod exchange;
#[cfg(feature = "extract")]
pub mod extract;
pub mod geo;
pub mod guidance;
pub mod motion;
pub mod settings;
pub mod sim;
pub mod trip;
pub mod voice;
pub mod wire;

/// Identifier of Roadtrip's data in a B2 group.
pub const APP_ID: &str = "org.nodusretis.roadtrip";

/// A language of the spoken texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Fr,
    En,
}
