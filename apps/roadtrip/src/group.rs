// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The link to the B2 group, in the browser: the page is served by `b2 web` of the user's
//! B2 node (`b2 web --page <the built app>`), and uses its HTTP API. Roadtrip gives its
//! data to a group as the data of the app `org.nodusretis.roadtrip`, and receives the data
//! of the other members in the node's live events. B2 encrypts it for the members of the
//! group; it does not read it.

use base64::Engine;
use futures_channel::mpsc::UnboundedSender;
use futures_util::StreamExt;
use gloo_net::eventsource::futures::EventSource;
use gloo_net::http::Request;
use roadtrip_core::APP_ID;
use serde::{Deserialize, Serialize};

/// The paths of the API of `b2 web`, relative to the page.
const ME: &str = "api/me";
const LOGIN: &str = "api/login";
const CHANNELS: &str = "api/channels";
const ACTION: &str = "api/action";
const EVENTS: &str = "api/events";

/// What the node of `b2 web` says of the user.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Me {
    pub nickname: String,
    /// The identifier that the node gives as the author of the data sent from it.
    pub peer_id: String,
}

/// The state of the link to the node.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// The page is not served by `b2 web`: no group (the demo works).
    Absent,
    /// `b2 web` asks for its access code.
    Locked,
    Ready(Me),
}

#[derive(Deserialize)]
struct Conversation {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}

#[derive(Deserialize)]
struct Channel {
    conversation: Conversation,
    name: String,
}

/// A group of the node that can carry the data of an app (a channel, not a private
/// conversation): (identifier, name shown).
pub type Group = (String, String);

/// Asks the node who the user is.
pub async fn node() -> Node {
    let Ok(r) = Request::get(ME).send().await else {
        return Node::Absent;
    };
    match r.status() {
        401 => Node::Locked,
        200 => r.json::<Me>().await.map_or(Node::Absent, Node::Ready),
        _ => Node::Absent,
    }
}

#[derive(Serialize)]
struct Login<'a> {
    code: &'a str,
}

/// Opens a session with the access code of `b2 web`.
pub async fn login(code: &str) -> Result<(), String> {
    let r = Request::post(LOGIN)
        .json(&Login { code })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.ok() {
        Ok(())
    } else {
        Err(format!("HTTP {}", r.status()))
    }
}

/// The channels of the node, the public timeline `#mesh` left out.
pub async fn groups() -> Result<Vec<Group>, String> {
    let r = Request::get(CHANNELS)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(format!("HTTP {}", r.status()));
    }
    let list: Vec<Channel> = r.json().await.map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .filter(|c| c.conversation.kind == "channel" && c.conversation.id != "#mesh")
        .map(|c| (c.conversation.id, c.name))
        .collect())
}

#[derive(Serialize)]
struct AppData<'a> {
    action: &'static str,
    channel: &'a str,
    app: &'static str,
    data: String,
}

/// Gives data of Roadtrip to the group.
pub async fn send(group: &str, data: &[u8]) -> Result<(), String> {
    let body = AppData {
        action: "app_data",
        channel: group,
        app: APP_ID,
        data: base64::engine::general_purpose::STANDARD.encode(data),
    };
    let r = Request::post(ACTION)
        .json(&body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.ok() {
        Ok(())
    } else {
        Err(format!("HTTP {}", r.status()))
    }
}

/// Data of Roadtrip received from a member of the group.
pub struct Received {
    pub peer: String,
    pub name: String,
    pub data: Vec<u8>,
    pub verified: bool,
}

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
}

/// Follows the live events of the node and gives the data of Roadtrip received in `group`
/// from the other members, until the stream ends or `tx` is closed.
pub async fn listen(
    group: String,
    me: String,
    tx: UnboundedSender<Received>,
) -> Result<(), String> {
    let mut source = EventSource::new(EVENTS).map_err(|e| e.to_string())?;
    let mut sub = source.subscribe("message").map_err(|e| e.to_string())?;
    while let Some(Ok((_, message))) = sub.next().await {
        let Some(text) = message.data().as_string() else {
            continue;
        };
        let Ok(e) = serde_json::from_str::<Event>(&text) else {
            continue;
        };
        let in_group = e.conversation.as_ref().is_some_and(|c| c.id == group);
        if e.event != "app_data" || e.app != APP_ID || !in_group || e.author == me {
            continue;
        }
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(&e.data) else {
            continue;
        };
        let received = Received {
            peer: e.author,
            name: e.author_nick,
            data,
            verified: e.verified,
        };
        if tx.unbounded_send(received).is_err() {
            break;
        }
    }
    source.close();
    Ok(())
}
