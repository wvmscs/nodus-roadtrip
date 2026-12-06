// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The node of Roadtrip for phones, run on a computer: the tests use it as the phone.
//!
//!   roadtrip-node --data <folder> --page <folder> [--nickname <name>]
//!                 [--connect <host:port>]… [--listen <endpoints>] [--no-internet]
//!
//! Writes « url <address> » then « code <code> » on standard output, and runs until
//! it is stopped (Ctrl-C or SIGTERM).

use roadtrip_node::{start, Config};

const USAGE: &str = "usage: roadtrip-node --data <folder> --page <folder> [--nickname <name>] \
[--connect <host:port>]... [--listen <endpoints>] [--no-internet]";

fn parse() -> Result<Config, String> {
    let mut cfg = Config {
        data_dir: Default::default(),
        page: Default::default(),
        nickname: "rider".into(),
        connect: Vec::new(),
        listen: None,
        internet: true,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a}: value missing"));
        match a.as_str() {
            "--data" => cfg.data_dir = value()?.into(),
            "--page" => cfg.page = value()?.into(),
            "--nickname" => cfg.nickname = value()?,
            "--connect" => cfg.connect.push(value()?),
            "--listen" => cfg.listen = Some(value()?),
            "--no-internet" => cfg.internet = false,
            _ => return Err(format!("{a}: unknown option")),
        }
    }
    if cfg.data_dir.as_os_str().is_empty() || cfg.page.as_os_str().is_empty() {
        return Err("--data and --page are needed".into());
    }
    Ok(cfg)
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let cfg = match parse() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return std::process::ExitCode::from(2);
        }
    };
    let running = match start(cfg).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return std::process::ExitCode::FAILURE;
        }
    };
    println!("url {}", running.url);
    println!("code {}", running.code);
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    drop(running);
    std::process::ExitCode::SUCCESS
}
