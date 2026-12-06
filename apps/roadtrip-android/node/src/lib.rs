// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The B2 node that Roadtrip carries on phones.
//!
//! On a phone, Roadtrip has its own node, apart from the NodusRetis app (owner's decision
//! of 2026-12-06: no bridge between apps for now). The node is the one of the B2 apps
//! ([`b2_app_node::start`]); it serves the Roadtrip page and the API of `b2 web`
//! ([`b2_web::router`]) on the phone's loopback, at a port chosen by the system, with an
//! access code drawn at random. The app's web view opens the address with the code; no
//! other app of the phone knows the code. It is `b2 run` and `b2 web --page` in one
//! process: the page is the same as on the web.
//!
//! The API reaches the node through the node's control socket, in the node's folder (the
//! app's private storage), as with `b2 web`.

use std::path::PathBuf;
use std::sync::Mutex;

use b2_app_node::{LocalConfig, NodeAccess};

/// What [`start`] needs.
#[derive(Clone, Debug)]
pub struct Config {
    /// The node's folder.
    pub data_dir: PathBuf,
    /// The page's files (a `dx bundle` output, with `index.html`).
    pub page: PathBuf,
    /// Nickname of a new node; an existing node keeps its own.
    pub nickname: String,
    /// Nodes to join with the direct transport, `host:port`.
    pub connect: Vec<String>,
    /// Where to accept direct links (see `b2-listen`); `None`: the node's setting.
    pub listen: Option<String>,
    /// Nostr, location channels and media through Tor, as in the B2 apps.
    pub internet: bool,
}

/// The running node and page.
pub struct Running {
    /// The page's address on the loopback, `http://127.0.0.1:<port>/`.
    pub url: String,
    /// The page's access code.
    pub code: String,
    server: tokio::task::JoinHandle<()>,
    control: tokio::task::JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.server.abort();
        self.control.abort();
    }
}

/// Starts the node and serves the page. Runs on the current Tokio runtime.
pub async fn start(cfg: Config) -> Result<Running, String> {
    if !cfg.page.join("index.html").is_file() {
        return Err(format!("{}: no index.html", cfg.page.display()));
    }
    std::fs::create_dir_all(&cfg.data_dir)
        .map_err(|e| format!("{}: {e}", cfg.data_dir.display()))?;
    let local = b2_app_node::start(LocalConfig {
        data_dir: cfg.data_dir.clone(),
        nickname: cfg.nickname.clone(),
        role: Default::default(),
        connect: cfg.connect.clone(),
        listen: cfg.listen.clone(),
        radio: None,
        internet: cfg.internet,
        pin: None,
    })
    .await
    .map_err(|e| format!("node: {e}"))?;
    let NodeAccess::Inside(handle) = local.node() else {
        return Err("the node is not in this process".into());
    };
    let socket = b2_node::control::socket_path(&cfg.data_dir);
    let control = b2_node::control::serve(handle.clone(), socket.clone())
        .await
        .map_err(|e| format!("control socket: {e}"))?;
    // The system chooses the port: no fixed port that another app could take first.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| format!("loopback: {e}"))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let code = b2_web::random_code();
    let web = b2_web::Config {
        socket,
        listen: None,
        static_dir: cfg.page.clone(),
        allowed_hosts: vec![addr.to_string(), format!("localhost:{}", addr.port())],
        access_code: code.clone(),
        role: Default::default(),
        profile_file: Some(cfg.data_dir.join(b2_app_node::PROFILE_FILE)),
        data_dir: Some(cfg.data_dir.clone()),
        tls: None,
        base_path: None,
        max_upload: b2_web::MAX_UPLOAD,
        demo: None,
    };
    let app = b2_web::router(&web);
    let server = tokio::spawn(async move {
        // The node lives as long as its page.
        let _local = local;
        if let Err(e) = axum::serve(listener, app).await {
            eprintln!("roadtrip page: {e}");
        }
    });
    Ok(Running {
        url: format!("http://{addr}/"),
        code,
        server,
        control,
    })
}

// --- Android ---------------------------------------------------------------------------

static RUNTIME: Mutex<Option<tokio::runtime::Runtime>> = Mutex::new(None);
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// Starts the node once in this process: « <address>\n<code> », or « !<why> ». A second
/// call gives the same answer while the node runs.
pub fn start_blocking(cfg: Config) -> String {
    if let Some(r) = RUNNING.lock().unwrap().as_ref() {
        if !r.server.is_finished() {
            return format!("{}\n{}", r.url, r.code);
        }
    }
    let mut rt = RUNTIME.lock().unwrap();
    if rt.is_none() {
        match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("roadtrip-node")
            .build()
        {
            Ok(r) => *rt = Some(r),
            Err(e) => return format!("!runtime: {e}"),
        }
    }
    let rt = rt.as_ref().unwrap();
    match rt.block_on(start(cfg)) {
        Ok(r) => {
            let answer = format!("{}\n{}", r.url, r.code);
            *RUNNING.lock().unwrap() = Some(r);
            answer
        }
        Err(e) => format!("!{e}"),
    }
}

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use jni::objects::{JClass, JString};
    use jni::sys::jstring;
    use jni::JNIEnv;

    fn text(env: &mut JNIEnv, s: &JString) -> String {
        env.get_string(s).map(Into::into).unwrap_or_default()
    }

    /// `Node.start(dataDir, page, nickname)` (Kotlin): « <address>\n<code> » or
    /// « !<why> ». Blocks the calling thread until the node is up: call it off the UI
    /// thread.
    #[no_mangle]
    pub extern "system" fn Java_org_nodusretis_roadtrip_Node_start<'l>(
        mut env: JNIEnv<'l>,
        _class: JClass<'l>,
        data_dir: JString<'l>,
        page: JString<'l>,
        nickname: JString<'l>,
    ) -> jstring {
        let cfg = Config {
            data_dir: text(&mut env, &data_dir).into(),
            page: text(&mut env, &page).into(),
            nickname: text(&mut env, &nickname),
            connect: Vec::new(),
            listen: None,
            internet: true,
        };
        let answer = start_blocking(cfg);
        env.new_string(answer)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut())
    }
}
