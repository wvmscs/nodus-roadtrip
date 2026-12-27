// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The link to the B2 group in the native app: the app carries its own B2 node and calls
//! it in its own process, through the trait `Network` of `b2-app-core`, as the NodusRetis
//! app does (`b2_app_node::start`). The node listens nowhere and joins no address given
//! here: it reaches the others through the Internet (Nostr through Tor) as the NodusRetis
//! app does. Its folder is in the app's private storage: Android deletes it when the app is
//! uninstalled.

use std::path::{Path, PathBuf};

use b2_app_core::api::LiveSend;
use b2_app_core::network::Network;
use b2_app_core::{Action, Conversation, Role, ServerEvent};
use b2_app_node::{Local, LocalConfig};
use base64::Engine;
use futures_channel::mpsc::UnboundedSender;
use roadtrip_core::APP_ID;
use tokio::sync::OnceCell;

use super::{incoming, Group, Incoming, Me, Node, To};

/// The name the node gives to the app in its journal.
const APP_NAME: &str = "Roadtrip";
/// The nickname of a new node.
const NICKNAME: &str = "roadtrip";

/// The node, started at the first call (after the map is on screen). A start that failed
/// is not kept: the next call starts it again (a cause that passed, such as a full
/// storage freed, no longer stops the app).
static NODE: OnceCell<Local> = OnceCell::const_new();

/// The node's folder: `b2` in the app's private storage.
fn data_dir() -> Result<PathBuf, String> {
    Ok(crate::device::app_dir()?.join("b2"))
}

/// Where a node of this app starts: its folder, and, for the tests only, the direct
/// links (the app itself never listens and joins no address).
struct Start {
    dir: PathBuf,
    listen: Option<String>,
    connect: Vec<String>,
    internet: bool,
}

impl Start {
    fn app(dir: PathBuf) -> Self {
        Start {
            dir,
            listen: None,
            connect: Vec::new(),
            internet: true,
        }
    }
}

/// Starts a node: checks that its folder can be written, then opens (or creates) its keys
/// and runs it. The error is the cause, in one line.
async fn start(s: Start) -> Result<Local, String> {
    check_folder(&s.dir)?;
    let local = b2_app_node::start(LocalConfig {
        data_dir: s.dir,
        nickname: NICKNAME.into(),
        // The rider owns the node: every function of the app is allowed.
        role: Role::Admin,
        connect: s.connect,
        listen: s.listen,
        radio: None,
        internet: s.internet,
        pin: None,
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(local.with_app(APP_NAME))
}

/// The node's folder exists and can be written.
fn check_folder(dir: &Path) -> Result<(), String> {
    let cause = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(cause)?;
    let probe = dir.join(".roadtrip-write-check");
    std::fs::write(&probe, b"ok").map_err(cause)?;
    std::fs::remove_file(&probe).map_err(cause)
}

/// The node of `cell`, started with `start()` when it is not running yet.
async fn started(
    cell: &OnceCell<Local>,
    start_with: impl FnOnce() -> Result<Start, String>,
) -> Result<&Local, String> {
    cell.get_or_try_init(|| async { start(start_with()?).await })
        .await
}

async fn local() -> Result<&'static Local, String> {
    started(&NODE, || Ok(Start::app(data_dir()?))).await
}

/// Starts the node the first time, and says who the user is. The app has no access code:
/// the screen and the node are in one process.
pub async fn node() -> Node {
    match local().await {
        Ok(l) => match me_of(l).await {
            Ok(me) => Node::Ready(me),
            Err(e) => Node::Failed(e),
        },
        Err(e) => Node::Failed(e),
    }
}

/// The node's Tor setting: a map download follows it (docs/map-download.md, M8b).
pub async fn tor() -> Result<bool, String> {
    let me = local().await?.me().await.map_err(|e| e.to_string())?;
    Ok(me.tor)
}

/// No access code in the native app.
pub async fn login(_code: &str) -> Result<(), String> {
    Ok(())
}

pub async fn groups() -> Result<Vec<Group>, String> {
    groups_of(local().await?).await
}

/// Joins the group `name` (a channel, created when nobody has it yet) with its password.
pub async fn join(name: &str, password: &str) -> Result<(), String> {
    join_of(local().await?, name, password).await
}

/// Gives data of Roadtrip to the group.
pub async fn send(group: &str, data: &[u8]) -> Result<(), String> {
    send_of(local().await?, group, data).await
}

/// Opens a voice message (B2's live voice: encrypted for the members of the group, or
/// end-to-end for one member); returns its identifier.
pub async fn voice_open(to: To<'_>) -> Result<String, String> {
    voice_open_of(local().await?, to).await
}

/// Sends frames (AAC, base64) in the open voice message.
pub async fn voice_frames(burst: &str, frames: &[String]) -> Result<(), String> {
    live(
        local().await?,
        LiveSend::VoiceFrames {
            burst: burst.into(),
            frames: frames.to_vec(),
        },
    )
    .await
    .map(drop)
}

pub async fn voice_close(burst: &str) -> Result<(), String> {
    live(
        local().await?,
        LiveSend::VoiceClose {
            burst: burst.into(),
            cancel: false,
        },
    )
    .await
    .map(drop)
}

/// Follows the live events of the node and gives what the other members send in `group`
/// (Roadtrip's data, voice, texts), until the node stops or `tx` is closed.
pub async fn listen(
    group: String,
    me: String,
    tx: UnboundedSender<Incoming>,
) -> Result<(), String> {
    listen_of(local().await?, group, me, tx).await
}

// --- The functions on one node (the app's, or a node of the tests) ------------------------

async fn me_of(l: &Local) -> Result<Me, String> {
    let me = l.me().await.map_err(|e| e.to_string())?;
    Ok(Me {
        nickname: me.nickname,
        peer_id: me.peer_id,
    })
}

/// The channels of the node, the public timeline `#mesh` left out.
async fn groups_of(l: &Local) -> Result<Vec<Group>, String> {
    let list = l.channels().await.map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .filter_map(|c| match c.conversation {
            Conversation::Channel(id) if id != "#mesh" => Some((id, c.name)),
            _ => None,
        })
        .collect())
}

async fn join_of(l: &Local, name: &str, password: &str) -> Result<(), String> {
    l.act(&Action::Join {
        channel: super::channel_name(name),
        password: (!password.is_empty()).then(|| password.to_string()),
        claim: false,
        invite: false,
    })
    .await
    .map_err(|e| e.to_string())
}

async fn send_of(l: &Local, group: &str, data: &[u8]) -> Result<(), String> {
    l.act(&Action::AppData {
        channel: group.into(),
        app: APP_ID.into(),
        data: base64::engine::general_purpose::STANDARD.encode(data),
    })
    .await
    .map_err(|e| e.to_string())
}

async fn live(l: &Local, req: LiveSend) -> Result<Option<String>, String> {
    l.live(&req).await.map_err(|e| e.to_string())
}

async fn voice_open_of(l: &Local, to: To<'_>) -> Result<String, String> {
    let conversation = match to {
        To::Group(id) => Conversation::Channel(id.into()),
        To::Private(id) => Conversation::Private(id.into()),
    };
    live(l, LiveSend::VoiceOpen { conversation })
        .await?
        .ok_or_else(|| "no voice message identifier".to_string())
}

async fn listen_of(
    l: &Local,
    group: String,
    me: String,
    tx: UnboundedSender<Incoming>,
) -> Result<(), String> {
    let mut events = l.events();
    while let Some(e) = events.next().await {
        // The same JSON as the events of `b2 web`: one reading for both engines.
        let Ok(json) = serde_json::to_string::<ServerEvent>(&e) else {
            continue;
        };
        let Some(incoming) = incoming(&json, &group, &me) else {
            continue;
        };
        if tx.unbounded_send(incoming).is_err() {
            break;
        }
    }
    Ok(())
}

/// « Native group »: two nodes in one process, through the code of the app. They are
/// joined by the direct transport on the loopback: only the test listens.
#[cfg(test)]
mod tests {
    use super::*;
    use futures_channel::mpsc::{unbounded, UnboundedReceiver};
    use futures_util::StreamExt;
    use std::time::Duration;

    const GROUP: &str = "rt-native-test";
    const PASSWORD: &str = "a password of the ride";

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    async fn next(rx: &mut UnboundedReceiver<Incoming>) -> Incoming {
        tokio::time::timeout(Duration::from_secs(20), rx.next())
            .await
            .expect("nothing received in 20 s")
            .expect("listen ended")
    }

    /// A3, A4, A5: two riders of one group exchange Roadtrip's data, the group voice, a
    /// private voice and a text.
    #[tokio::test(flavor = "multi_thread")]
    async fn two_riders_exchange_through_the_app_code() {
        let dirs = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let port = free_port();
        let a = start(Start {
            dir: dirs.0.path().join("b2"),
            listen: Some(format!("127.0.0.1:{port}")),
            connect: Vec::new(),
            internet: false,
        })
        .await
        .unwrap();
        let b = start(Start {
            dir: dirs.1.path().join("b2"),
            listen: None,
            connect: vec![format!("127.0.0.1:{port}")],
            internet: false,
        })
        .await
        .unwrap();
        // A3: the user, without a login.
        let me_a = me_of(&a).await.unwrap();
        let me_b = me_of(&b).await.unwrap();
        assert!(!me_a.peer_id.is_empty() && me_a.peer_id != me_b.peer_id);

        for l in [&a, &b] {
            join_of(l, GROUP, PASSWORD).await.unwrap();
        }
        let group = super::super::channel_name(GROUP);
        assert!(groups_of(&a)
            .await
            .unwrap()
            .iter()
            .any(|(id, _)| *id == group));

        let (tx, mut rx) = unbounded();
        let a_ref: &'static Local = Box::leak(Box::new(a));
        let me = me_a.peer_id.clone();
        let g = group.clone();
        tokio::spawn(async move { listen_of(a_ref, g, me, tx).await });

        // A4: a position (Roadtrip's data) of B reaches A. The direct link may take a
        // moment: B sends again each second until A has it.
        let data = b"position of B".to_vec();
        let got = loop {
            send_of(&b, &group, &data).await.unwrap();
            match tokio::time::timeout(Duration::from_secs(1), rx.next()).await {
                Ok(Some(Incoming::Data(r))) => break r,
                Ok(Some(_)) | Err(_) => continue,
                Ok(None) => panic!("listen ended"),
            }
        };
        assert_eq!(got.data, data);
        assert_eq!(got.peer, me_b.peer_id);
        while let Ok(Some(_)) = tokio::time::timeout(Duration::from_millis(300), rx.next()).await {}

        // A5: the group voice, frame by frame.
        let frame = "AQID".to_string();
        let burst = voice_open_of(&b, To::Group(&group)).await.unwrap();
        live(
            &b,
            LiveSend::VoiceFrames {
                burst: burst.clone(),
                frames: vec![frame.clone()],
            },
        )
        .await
        .unwrap();
        live(
            &b,
            LiveSend::VoiceClose {
                burst,
                cancel: false,
            },
        )
        .await
        .unwrap();
        let mut phases = Vec::new();
        let mut frames = Vec::new();
        while !phases.contains(&"ended".to_string()) {
            if let Incoming::Voice {
                private,
                phase,
                frames: f,
                author,
                ..
            } = next(&mut rx).await
            {
                assert!(!private);
                assert_eq!(author, me_b.peer_id);
                frames.extend(f);
                phases.push(phase);
            }
        }
        assert_eq!(frames, vec![frame.clone()]);

        // A5: a private voice from B to A (the private call). B knows A once A announced
        // itself on the link; the first private frames set up the end-to-end session, so B
        // talks until A hears it, as a rider holds the button.
        for _ in 0..40 {
            let peers = b.peers().await.unwrap();
            if peers.iter().any(|p| p.peer_id == me_a.peer_id) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let burst = voice_open_of(&b, To::Private(&me_a.peer_id)).await.unwrap();
        let heard = 'talk: {
            for _ in 0..30 {
                live(
                    &b,
                    LiveSend::VoiceFrames {
                        burst: burst.clone(),
                        frames: vec![frame.clone(); 4],
                    },
                )
                .await
                .unwrap();
                while let Ok(Some(x)) =
                    tokio::time::timeout(Duration::from_millis(1_000), rx.next()).await
                {
                    if let Incoming::Voice { private: true, .. } = x {
                        break 'talk true;
                    }
                }
            }
            false
        };
        live(
            &b,
            LiveSend::VoiceClose {
                burst,
                cancel: false,
            },
        )
        .await
        .unwrap();
        assert!(heard, "A did not hear the private voice of B in 30 s");
        while let Ok(Some(_)) = tokio::time::timeout(Duration::from_millis(500), rx.next()).await {}

        // A5, A11: a text of B in the group, which A reads aloud while riding.
        b.send(&Conversation::Channel(group.clone()), "on repart")
            .await
            .unwrap();
        loop {
            if let Incoming::Text { text, .. } = next(&mut rx).await {
                assert_eq!(text, "on repart");
                break;
            }
        }
    }

    /// A8: a folder that cannot be written gives the cause in one line.
    #[tokio::test]
    async fn a_folder_that_cannot_be_written_gives_its_cause() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let err = start(Start::app(file.path().join("b2")))
            .await
            .err()
            .expect("the node must not start");
        assert!(err.contains(&file.path().display().to_string()), "{err}");
        assert!(!err.contains('\n'));
    }

    /// A8: after a failed start, the next call starts the node once the cause is gone.
    #[tokio::test]
    async fn a_failed_start_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("files");
        // A file where the app's folder should be: the node's folder cannot be made.
        std::fs::write(&blocker, b"").unwrap();
        let cell = OnceCell::new();
        let at = || {
            Ok(Start {
                dir: blocker.join("b2"),
                listen: None,
                connect: Vec::new(),
                internet: false,
            })
        };
        assert!(started(&cell, at).await.is_err());
        std::fs::remove_file(&blocker).unwrap();
        let me = me_of(started(&cell, at).await.unwrap()).await.unwrap();
        assert!(!me.peer_id.is_empty());
    }

    /// A13: a node started again on its folder keeps its identity and its groups.
    #[test]
    fn a_node_started_again_keeps_identity_and_groups() {
        let dir = tempfile::tempdir().unwrap();
        let open = |join: bool| {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let r = rt.block_on(async {
                let l = start(Start {
                    dir: dir.path().join("b2"),
                    listen: None,
                    connect: Vec::new(),
                    internet: false,
                })
                .await
                .unwrap();
                if join {
                    join_of(&l, GROUP, PASSWORD).await.unwrap();
                }
                let fingerprint = l.me().await.unwrap().fingerprint;
                (fingerprint, groups_of(&l).await.unwrap())
            });
            // The node stops with its runtime.
            rt.shutdown_timeout(Duration::from_secs(5));
            r
        };
        let first = open(true);
        let again = open(false);
        assert_eq!(first.0, again.0);
        assert!(again.1.iter().any(|(id, _)| id.ends_with(GROUP)));
    }
}
