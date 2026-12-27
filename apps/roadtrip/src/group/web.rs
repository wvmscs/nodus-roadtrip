// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The link to the B2 group, in the browser: the page is served by `b2 web` of the user's
//! B2 node (`b2 web --page <the built app>`), and uses its HTTP API.

use base64::Engine;
use futures_channel::mpsc::UnboundedSender;
use futures_util::StreamExt;
use gloo_net::eventsource::futures::EventSource;
use gloo_net::http::Request;
use roadtrip_core::APP_ID;
use serde::{Deserialize, Serialize};

use super::{incoming, Group, Incoming, Me, Node, To};

/// The paths of the API of `b2 web`, relative to the page.
const ME: &str = "api/me";
const LOGIN: &str = "api/login";
const CHANNELS: &str = "api/channels";
const ACTION: &str = "api/action";
const EVENTS: &str = "api/events";
const LIVE: &str = "api/live";

#[derive(Deserialize)]
struct Channel {
    conversation: super::Conversation,
    name: String,
}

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
/// Joins the group `name` (a channel, created when nobody has it yet) with its password.
pub async fn join(name: &str, password: &str) -> Result<(), String> {
    let body = serde_json::json!({
        "action": "join",
        "channel": super::channel_name(name),
        "password": (!password.is_empty()).then_some(password),
    });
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

async fn post<B: Serialize>(path: &str, body: &B) -> Result<serde_json::Value, String> {
    let r = Request::post(path)
        .json(body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(format!("HTTP {}", r.status()));
    }
    r.json().await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ConversationRef<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: &'a str,
}

#[derive(Serialize)]
#[serde(tag = "op")]
enum LiveSend<'a> {
    #[serde(rename = "voice_open")]
    Open { conversation: ConversationRef<'a> },
    #[serde(rename = "voice_frames")]
    Frames {
        burst: &'a str,
        frames: &'a [String],
    },
    #[serde(rename = "voice_close")]
    Close { burst: &'a str, cancel: bool },
}

/// Opens a voice message (B2's live voice: encrypted for the members of the group, or
/// end-to-end for one member); returns its identifier.
pub async fn voice_open(to: To<'_>) -> Result<String, String> {
    let conversation = match to {
        To::Group(id) => ConversationRef {
            kind: "channel",
            id,
        },
        To::Private(id) => ConversationRef {
            kind: "private",
            id,
        },
    };
    let answer = post(LIVE, &LiveSend::Open { conversation }).await?;
    answer["id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "no voice message identifier".to_string())
}

/// Sends frames (AAC, base64) in the open voice message.
pub async fn voice_frames(burst: &str, frames: &[String]) -> Result<(), String> {
    post(LIVE, &LiveSend::Frames { burst, frames })
        .await
        .map(drop)
}

pub async fn voice_close(burst: &str) -> Result<(), String> {
    post(
        LIVE,
        &LiveSend::Close {
            burst,
            cancel: false,
        },
    )
    .await
    .map(drop)
}

/// Follows the live events of the node and gives what the other members send in `group`
/// (Roadtrip's data, voice, texts), until the stream ends or `tx` is closed.
pub async fn listen(
    group: String,
    me: String,
    tx: UnboundedSender<Incoming>,
) -> Result<(), String> {
    let mut source = EventSource::new(EVENTS).map_err(|e| e.to_string())?;
    let mut sub = source.subscribe("message").map_err(|e| e.to_string())?;
    while let Some(Ok((_, message))) = sub.next().await {
        let Some(text) = message.data().as_string() else {
            continue;
        };
        let Some(incoming) = incoming(&text, &group, &me) else {
            continue;
        };
        if tx.unbounded_send(incoming).is_err() {
            break;
        }
    }
    source.close();
    Ok(())
}
