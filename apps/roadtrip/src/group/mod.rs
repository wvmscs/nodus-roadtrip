// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The link to the B2 group. Roadtrip gives its data to a group as the data of the app
//! `org.nodusretis.roadtrip`, and receives the data of the other members in the node's
//! live events. The group voice is B2's live voice in the group, and the texts are the
//! group's messages. B2 encrypts all of it for the members of the group; it does not read
//! Roadtrip's data.
//!
//! Two engines, one set of functions:
//! - the web page ([`web`]): the node of `b2 web`, which serves the page, through its HTTP
//!   API;
//! - the native app ([`native`]): the app's own node, called in the app's process, through
//!   the trait `Network` of `b2-app-core`, as the NodusRetis app does. Nothing listens.

use base64::Engine;
use roadtrip_core::APP_ID;
use serde::Deserialize;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;

/// What the node says of the user.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Me {
    pub nickname: String,
    /// The identifier that the node gives as the author of the data sent from it.
    pub peer_id: String,
}

/// The state of the link to the node.
#[derive(Clone, Debug, PartialEq)]
// Each engine has its own states: the web page's node may be absent or locked, the app's
// own node may fail to start.
#[allow(dead_code)]
pub enum Node {
    /// The page is not served by `b2 web`: no group (the demo works).
    Absent,
    /// `b2 web` asks for its access code.
    Locked,
    /// The app's own node could not start: the cause, in one line.
    Failed(String),
    Ready(Me),
}

/// A group of the node that can carry the data of an app (a channel, not a private
/// conversation): (identifier, name shown).
pub type Group = (String, String);

/// Where a voice message goes.
#[derive(Clone, Copy, Debug)]
pub enum To<'a> {
    /// The group (a channel of the node).
    Group(&'a str),
    /// One member, privately (its peer).
    Private(&'a str),
}

/// What the group gives to the app, from the live events of the node.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    /// Data of Roadtrip from a member.
    Data(Received),
    /// A part of a voice message of a member, to the group or to this rider only
    /// (`private`): `phase` is `started`, `frames`, `ended` or `canceled`; the frames are
    /// AAC in base64.
    Voice {
        author: String,
        private: bool,
        burst: String,
        phase: String,
        frames: Vec<String>,
    },
    /// A text of a member.
    Text { author: String, text: String },
}

/// Data of Roadtrip received from a member of the group.
#[derive(Debug, PartialEq)]
pub struct Received {
    pub peer: String,
    pub name: String,
    pub data: Vec<u8>,
    pub verified: bool,
}

#[derive(Deserialize)]
struct Conversation {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}

/// A live event of the node, in its JSON form (`b2-app-core`'s `ServerEvent`): the same
/// for both engines.
#[derive(Deserialize)]
struct Event {
    event: String,
    #[serde(default)]
    conversation: Option<Conversation>,
    #[serde(default)]
    author: String,
    #[serde(default)]
    author_nick: String,
    #[serde(default)]
    app: String,
    #[serde(default)]
    data: String,
    #[serde(default)]
    verified: bool,
    #[serde(default)]
    burst: String,
    #[serde(default)]
    phase: String,
    #[serde(default)]
    frames: Vec<String>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    outgoing: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    retracted: bool,
}

/// What a live event of the node (JSON) gives to the app riding in `group` as `me`: what
/// the other members send in the group (Roadtrip's data, voice, texts), and the voice
/// sent to this rider privately.
fn incoming(json: &str, group: &str, me: &str) -> Option<Incoming> {
    let e = serde_json::from_str::<Event>(json).ok()?;
    let in_group = e.conversation.as_ref().is_some_and(|c| c.id == group);
    let private = e.conversation.as_ref().is_some_and(|c| c.kind == "private");
    // A private voice is the only thing taken outside the group: the private exchange.
    let wanted = in_group || (private && e.event == "live_voice");
    if !wanted || e.author == me {
        return None;
    }
    match e.event.as_str() {
        "app_data" if e.app == APP_ID => {
            let data = base64::engine::general_purpose::STANDARD
                .decode(&e.data)
                .ok()?;
            Some(Incoming::Data(Received {
                peer: e.author,
                name: e.author_nick,
                data,
                verified: e.verified,
            }))
        }
        "live_voice" => Some(Incoming::Voice {
            author: e.author,
            private,
            burst: e.burst,
            phase: e.phase,
            frames: e.frames,
        }),
        "message" if !e.outgoing && !e.hidden && !e.retracted && !e.text.is_empty() => {
            Some(Incoming::Text {
                author: e.author_nick,
                text: e.text,
            })
        }
        _ => None,
    }
}

/// The name of a group as the user types it: a channel starts with `#`.
pub fn channel_name(typed: &str) -> String {
    let name = typed.trim().trim_start_matches('#');
    format!("#{name}")
}
