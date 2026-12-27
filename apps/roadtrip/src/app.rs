// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The screens: the welcome screen (consent to the GPS, or the demo), the riding screen
//! (sound only) and the stopped screen (map, group, meeting point). The change between the
//! riding and the stopped screen follows roadtrip-core: above 10 km/h for 5 s, below for
//! 60 s; a passenger keeps the stopped screen.
//!
//! With a group, the rider talks to the group (push to talk, or open intercom) and hears
//! the others; a text that arrives while riding is a sound or is read aloud, and waits in
//! the messages for the stop.

use std::collections::VecDeque;

use dioxus::core::Task;
use dioxus::prelude::*;
use futures_channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use futures_util::{stream, StreamExt};
use roadtrip_core::announce::{announce, Inbox};
use roadtrip_core::command::{self, Command, Earcon, Resolution, SpokenName};
use roadtrip_core::exchange::{Exchange, State, Step};
use roadtrip_core::motion::Mode;
use roadtrip_core::settings::{Settings, TalkMode, TextWhileRiding};
use roadtrip_core::trip::{Received, Trip};
use roadtrip_core::voice::{Talk, TalkOut};
use roadtrip_core::Lang;

use crate::demo::{Demo, DEFAULT_START};
use crate::device::voice::{self, Mic, MicEvent};
use crate::device::{self, map, Gps, GpsEvent};
use crate::group::{self, Incoming, Node, To};
use crate::texts::{age, texts};

const SETTINGS_KEY: &str = "roadtrip.settings";

/// Where the position comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Gps,
    Demo,
}

fn load_settings() -> Settings {
    device::load(SETTINGS_KEY)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(settings: &Settings) {
    if let Ok(json) = serde_json::to_string(settings) {
        device::save(SETTINGS_KEY, &json);
    }
}

/// The B2 group that the trip shares its data with: none in the demo, or when the page is
/// not served by `b2 web`.
#[derive(Clone, Copy)]
struct Link {
    group: Signal<Option<String>>,
    error: Signal<Option<String>>,
}

impl Link {
    /// Gives data of Roadtrip to the group, which B2 carries to its members.
    fn share(self, data: Option<Vec<u8>>) {
        let (Some(data), Some(group)) = (data, self.group.peek().clone()) else {
            return;
        };
        let mut error = self.error;
        spawn(async move {
            if let Err(e) = group::send(&group, &data).await {
                error.set(Some(e));
            }
        });
    }
}

/// The sound of the trip: the group voice, and the texts kept for the stop.
#[derive(Clone, Copy)]
struct Voice {
    talk: Signal<Talk<String>>,
    /// The orders to the voice task, while a group is open.
    orders: Signal<Option<UnboundedSender<Order>>>,
    /// The name of the microphone (a Bluetooth headset when one is connected).
    microphone: Signal<Option<String>>,
    inbox: Signal<Inbox>,
    /// The private exchange with one member.
    exchange: Signal<Exchange>,
    /// « Silence »: the group voice is muted.
    muted: Signal<bool>,
    /// The voice commands: `None` while the model loads, then ready or why not.
    commands: Signal<Option<Result<(), String>>>,
    /// A voice command is being heard.
    listening: Signal<bool>,
}

/// How a member's name is said: the nickname, without the end of its key (« rt-b#43eb »).
fn spoken(name: &str) -> String {
    name.split('#').next().unwrap_or(name).to_string()
}

impl Voice {
    fn order(self, order: Order) {
        if let Some(tx) = self.orders.peek().as_ref() {
            let _ = tx.unbounded_send(order);
        }
    }

    /// Changes the private exchange, and does what it asks. When the voice goes elsewhere
    /// (the group or one member), an open voice message is closed.
    fn exchange(self, lang: Lang, link: Link, f: impl FnOnce(&mut Exchange) -> Vec<Step>) {
        let mut exchange = self.exchange;
        let before = exchange.peek().private_peer().map(str::to_string);
        let steps = f(&mut exchange.write());
        if exchange.peek().private_peer() != before.as_deref() {
            self.order(Order::Stop);
        }
        for step in steps {
            match step {
                Step::Send(m) => link.share(m.encode().ok()),
                Step::Sound(e) => voice::earcon(e),
                Step::Say(text) => device::speak(&text, lang),
            }
        }
    }

    /// Listens for one voice command, then does it.
    fn command(self, lang: Lang, trip: Signal<Trip>, link: Link) {
        if *self.listening.peek()
            || self.talk.peek().sending()
            || !matches!(*self.commands.peek(), Some(Ok(())))
        {
            return;
        }
        let mut listening = self.listening;
        listening.set(true);
        voice::earcon(Earcon::Listen);
        let members: Vec<String> = trip
            .peek()
            .members()
            .iter()
            .map(|m| spoken(&m.name))
            .collect();
        let grammar = command::grammar(lang, &[], &members);
        spawn(async move {
            // The sound of « listening » first: it is not heard as the command.
            device::sleep_ms(200).await;
            let heard = device::commands::listen(lang, &grammar, 5_000).await;
            listening.set(false);
            match heard {
                Ok(text) => self.act(lang, trip, link, &text),
                Err(e) => {
                    let mut error = link.error;
                    error.set(Some(e));
                }
            }
        });
    }

    /// Does the command heard in `text`.
    fn act(self, lang: Lang, mut trip: Signal<Trip>, link: Link, text: &str) {
        let t = texts(lang);
        let now = device::now_ms();
        let Some(cmd) = command::parse(text) else {
            voice::earcon(Earcon::NotUnderstood);
            device::speak(t.not_understood, lang);
            return;
        };
        let say = |c: &Command, name: Option<&str>| {
            voice::earcon(c.earcon());
            let s = command::confirmation(lang, c, name);
            if !s.is_empty() {
                device::speak(&s, lang);
            }
        };
        match &cmd {
            Command::WhereAreOthers => {
                voice::earcon(cmd.earcon());
                device::speak(&spoken_guidance(&trip.peek(), now, lang), lang);
            }
            Command::ReadMessages => {
                voice::earcon(cmd.earcon());
                let mut inbox = self.inbox;
                let text = inbox.write().read_unread(lang);
                device::speak(text.as_deref().unwrap_or(t.no_messages), lang);
            }
            // The private exchange says itself what happens.
            Command::BackToGroup => self.exchange(lang, link, |x| x.back_to_group(lang, now)),
            Command::Answer => self.exchange(lang, link, |x| x.answer(lang, now)),
            Command::Private(heard) => {
                let names: Vec<SpokenName> = trip
                    .peek()
                    .members()
                    .iter()
                    .map(|m| SpokenName {
                        id: m.peer.clone(),
                        spoken: spoken(&m.name),
                    })
                    .collect();
                match command::resolve(heard, &names) {
                    Resolution::One(n) => {
                        let name = trip
                            .peek()
                            .members()
                            .iter()
                            .find(|m| m.peer == n.id)
                            .map(|m| m.name.clone())
                            .unwrap_or(n.spoken);
                        self.exchange(lang, link, |x| x.call(lang, &n.id, &name, now));
                    }
                    Resolution::Ambiguous(list) => {
                        voice::earcon(Earcon::Question);
                        device::speak(&command::which(lang, &list), lang);
                    }
                    Resolution::Unknown => {
                        voice::earcon(Earcon::NotUnderstood);
                        device::speak(t.not_understood, lang);
                    }
                }
            }
            Command::Group(_) => {
                voice::earcon(Earcon::NotUnderstood);
                device::speak(t.one_group, lang);
            }
            Command::Silence => {
                let mut muted = self.muted;
                let m = !*muted.peek();
                muted.set(m);
                say(&cmd, None);
            }
            Command::HidePosition => {
                let out = trip.write().set_hidden(true, now);
                link.share(out);
                say(&cmd, None);
            }
        }
    }

    /// The headset button: takes a call that rings, otherwise talks (push to talk).
    fn button(self, lang: Lang, link: Link) {
        if matches!(self.exchange.peek().state(), State::Ringing { .. }) {
            self.exchange(lang, link, |x| x.answer(lang, device::now_ms()));
        } else {
            self.order(Order::Toggle);
        }
    }
}

/// An order of the rider to the voice task.
enum Order {
    Press,
    Release,
    Toggle,
    Mode(Settings),
    /// Close what is open: the voice goes elsewhere.
    Stop,
}

/// Sends the voice messages to the group, in order. The frames that wait while a request
/// is on its way go together in the next one.
async fn send_voice(
    group: String,
    voice: Voice,
    mut rx: UnboundedReceiver<TalkOut<String>>,
    link: Link,
) {
    let mut error = link.error;
    let mut burst: Option<String> = None;
    let mut frames: Vec<String> = Vec::new();
    while let Some(first) = rx.next().await {
        let mut ops = vec![first];
        while let Ok(op) = rx.try_recv() {
            ops.push(op);
        }
        for op in ops {
            if let TalkOut::Frame(f) = op {
                frames.push(f);
                continue;
            }
            send_frames(&burst, &mut frames, link).await;
            match op {
                TalkOut::Open => {
                    // To the member of a private exchange, otherwise to the group.
                    let private = voice.exchange.peek().private_peer().map(str::to_string);
                    let to = match &private {
                        Some(peer) => To::Private(peer),
                        None => To::Group(&group),
                    };
                    match group::voice_open(to).await {
                        Ok(id) => burst = Some(id),
                        Err(e) => error.set(Some(e)),
                    }
                }
                TalkOut::Close => {
                    if let Some(id) = burst.take() {
                        if let Err(e) = group::voice_close(&id).await {
                            error.set(Some(e));
                        }
                    }
                }
                TalkOut::Frame(_) | TalkOut::Sound(_) => {}
            }
        }
        send_frames(&burst, &mut frames, link).await;
    }
}

async fn send_frames(burst: &Option<String>, frames: &mut Vec<String>, link: Link) {
    let list = std::mem::take(frames);
    // Without an open message (it failed), the frames are lost: the next press opens a
    // new one.
    if let (Some(id), false) = (burst, list.is_empty()) {
        if let Err(e) = group::voice_frames(id, &list).await {
            let mut error = link.error;
            error.set(Some(e));
        }
    }
}

/// The microphone and the voice to the group, until the task is cancelled: roadtrip-core
/// says when to send; the microphone is open only while it listens.
async fn talk_to(group: String, voice: Voice, orders: UnboundedReceiver<Order>, link: Link) {
    enum Event {
        Order(Order),
        Mic(MicEvent),
    }
    let mut error = link.error;
    let mut talk = voice.talk;
    let (mic_tx, mic_rx) = unbounded();
    let (out_tx, out_rx) = unbounded();
    let sender = send_voice(group, voice, out_rx, link);
    let drive = async move {
        let mut mic: Option<Mic> = None;
        // The level of each frame comes before its AAC frame, in the same order.
        let mut levels = VecDeque::new();
        let mut events = stream::select(orders.map(Event::Order), mic_rx.map(Event::Mic));
        while let Some(event) = events.next().await {
            let outs = {
                let mut t = talk.write();
                match event {
                    // While a call rings or waits, the microphone stays closed.
                    Event::Order(Order::Press) if voice.exchange.peek().can_talk() => t.press(),
                    Event::Order(Order::Toggle) if voice.exchange.peek().can_talk() => t.toggle(),
                    Event::Order(Order::Press | Order::Toggle) => Vec::new(),
                    Event::Order(Order::Release) => t.release(),
                    Event::Order(Order::Stop) => t.stop(),
                    Event::Order(Order::Mode(s)) => t.set_mode(s.talk, s.intercom),
                    Event::Mic(MicEvent::Level(l)) => {
                        levels.push_back(l);
                        Vec::new()
                    }
                    Event::Mic(MicEvent::Frame(f)) => {
                        let level = levels.pop_front().unwrap_or(-100.0);
                        t.frame(f, level)
                    }
                }
            };
            for out in outs {
                match out {
                    TalkOut::Sound(e) => voice::earcon(e),
                    out => {
                        let _ = out_tx.unbounded_send(out);
                    }
                }
            }
            let listening = talk.peek().listening();
            if listening && mic.is_none() {
                levels.clear();
                match Mic::open(mic_tx.clone()).await {
                    Ok(m) => mic = Some(m),
                    Err(e) => {
                        error.set(Some(e));
                        for out in talk.write().stop() {
                            if !matches!(out, TalkOut::Sound(_)) {
                                let _ = out_tx.unbounded_send(out);
                            }
                        }
                    }
                }
            } else if !listening {
                // Dropped: the browser closes the microphone.
                mic = None;
            }
        }
    };
    futures_util::join!(sender, drive);
}

/// Gives what the other members of the group send to the trip, until the task is
/// cancelled: their data, their voice, their texts. A member heard for the first time gets
/// this rider's position at once.
async fn receive(
    group: String,
    me: String,
    mut trip: Signal<Trip>,
    voice: Voice,
    lang: Lang,
    link: Link,
) {
    let (tx, mut rx) = unbounded();
    let listen = group::listen(group, me.clone(), tx);
    // The clock of the private exchange: a call that nobody takes ends.
    let clock = async move {
        loop {
            device::sleep_ms(1_000).await;
            voice.exchange(lang, link, |x| x.tick(lang, device::now_ms()));
        }
    };
    let mut inbox = voice.inbox;
    let apply = async move {
        while let Some(incoming) = rx.next().await {
            match incoming {
                Incoming::Data(r) => {
                    let now = device::now_ms();
                    let got = {
                        let mut trip = trip.write();
                        let known = trip.members().len();
                        let got = trip.on_data(&r.peer, &r.name, &r.data, r.verified);
                        if trip.members().len() > known {
                            link.share(trip.share_now(now));
                        }
                        got
                    };
                    if let Ok(Received::Call { to, signal, t_ms }) = got {
                        voice.exchange(lang, link, |x| {
                            x.on_signal(lang, &me, &r.peer, &r.name, &to, signal, t_ms, now)
                        });
                    }
                }
                Incoming::Voice {
                    author,
                    private,
                    burst,
                    phase,
                    frames,
                } => {
                    let x = voice.exchange.peek();
                    // The private voice of the member of the exchange, at full level; the
                    // group, lowered during a private exchange.
                    let gain = if private {
                        if x.private_peer() == Some(author.as_str()) {
                            1.0
                        } else {
                            0.0
                        }
                    } else if *voice.muted.peek() {
                        0.0
                    } else {
                        x.group_level()
                    };
                    drop(x);
                    voice::play(&burst, &phase, &frames, gain);
                }
                Incoming::Text { author, text } => {
                    inbox.write().push(&author, &text, device::now_ms());
                    let tr = trip.peek();
                    let said = announce(
                        lang,
                        tr.settings().text_while_riding,
                        tr.sound_only(),
                        &author,
                        &text,
                    );
                    drop(tr);
                    if let Some(a) = said {
                        voice::earcon(a.sound);
                        if let Some(speech) = a.speech {
                            device::speak(&speech, lang);
                        }
                    }
                }
            }
        }
    };
    let listen = async move {
        if let Err(e) = listen.await {
            let mut error = link.error;
            error.set(Some(e));
        }
    };
    futures_util::join!(listen, apply, clock);
}

/// Follows the source of the position until the task is cancelled.
async fn run(source: Source, mut trip: Signal<Trip>, mut now: Signal<u64>, link: Link) {
    let mut error = link.error;
    match source {
        Source::Gps => {
            let (tx, mut rx) = unbounded();
            // Dropped with the task: the browser stops following the position.
            let _gps = match Gps::start(tx) {
                Ok(gps) => gps,
                Err(e) => return error.set(Some(e)),
            };
            while let Some(event) = rx.next().await {
                match event {
                    GpsEvent::Fix(fix) => {
                        error.set(None);
                        let (_, out) = trip.write().on_fix(fix);
                        link.share(out);
                        now.set(device::now_ms());
                    }
                    GpsEvent::Error(e) => error.set(Some(e)),
                }
            }
        }
        Source::Demo => {
            let start = trip.peek().motion().position().unwrap_or(DEFAULT_START);
            let mut demo = Demo::new(start, trip.peek().settings(), device::now_ms());
            loop {
                let t = device::now_ms();
                let step = demo.step(t);
                {
                    let mut trip = trip.write();
                    // The demo shares nothing: its positions are not real.
                    trip.on_fix(step.fix);
                    for (peer, name, data) in &step.data {
                        let _ = trip.on_data(peer, name, data, true);
                    }
                }
                now.set(t);
                // The clock of the simulation: one step per second.
                device::sleep_ms(1_000).await;
            }
        }
    }
}

/// The guidance, as one text to read aloud.
fn spoken_guidance(trip: &Trip, now_ms: u64, lang: Lang) -> String {
    let list = trip.guidance(now_ms);
    if list.is_empty() {
        return texts(lang).nobody.to_string();
    }
    // Said without the end of the key that B2 adds to tell two nicknames apart.
    list.into_iter()
        .map(|mut g| {
            g.name = spoken(&g.name);
            g.phrase(lang)
        })
        .collect::<Vec<_>>()
        .join(". ")
}

#[component]
pub fn App() -> Element {
    let lang = use_hook(device::lang);
    let t = texts(lang);
    let trip = use_signal(|| Trip::new(load_settings()));
    let mut source = use_signal(|| None::<Source>);
    let mut tasks = use_signal(Vec::<Task>::new);
    let now = use_signal(device::now_ms);
    let error = use_signal(|| None::<String>);
    // The node: `b2 web`'s, which serves the page, or the app's own; `None` while asking
    // it (the app's own node is starting).
    let mut node = use_signal(|| None::<Node>);
    let mut groups = use_signal(Vec::<group::Group>::new);
    let mut chosen = use_signal(|| None::<String>);
    let active = use_signal(|| None::<String>);
    let link = use_context_provider(|| Link {
        group: active,
        error,
    });
    let voice = use_context_provider(|| Voice {
        talk: Signal::new(Talk::new(
            trip.peek().settings().talk,
            trip.peek().settings().intercom,
        )),
        orders: Signal::new(None),
        microphone: Signal::new(None),
        inbox: Signal::new(Inbox::default()),
        exchange: Signal::new(Exchange::new(trip.peek().settings())),
        muted: Signal::new(false),
        commands: Signal::new(None),
        listening: Signal::new(false),
    });

    let ask_node = move || {
        spawn(async move {
            let mut n = group::node().await;
            // Opened by an app with the code in the address: no code to type.
            if matches!(n, Node::Locked) {
                if let Some(code) = device::code_in_address() {
                    match group::login(&code).await {
                        Ok(()) => n = group::node().await,
                        Err(e) => {
                            let mut error = link.error;
                            error.set(Some(e));
                        }
                    }
                }
            }
            if matches!(n, Node::Ready(_)) {
                match group::groups().await {
                    Ok(list) => groups.set(list),
                    Err(e) => {
                        let mut error = link.error;
                        error.set(Some(e));
                    }
                }
            }
            node.set(Some(n));
        });
    };
    use_hook(ask_node);

    let mut start = move |s: Source| {
        let mut active = link.group;
        // Only the real position goes to the group.
        let shared = if s == Source::Gps { chosen() } else { None };
        active.set(shared.clone());
        source.set(Some(s));
        let mut list = vec![spawn(run(s, trip, now, link))];
        if let (Some(g), Some(Node::Ready(me))) = (shared, node()) {
            list.push(spawn(receive(
                g.clone(),
                me.peer_id,
                trip,
                voice,
                lang,
                link,
            )));
            let mut talk = voice.talk;
            let settings = trip.peek().settings().clone();
            talk.set(Talk::new(settings.talk, settings.intercom));
            let mut exchange = voice.exchange;
            exchange.set(Exchange::new(&settings));
            if voice::supported() {
                let (tx, rx) = unbounded();
                let mut orders = voice.orders;
                orders.set(Some(tx));
                list.push(spawn(talk_to(g, voice, rx, link)));
                // Asked now, on the click: not while riding.
                let mut microphone = voice.microphone;
                spawn(async move {
                    match voice::prepare().await {
                        Ok(name) => microphone.set(Some(name)),
                        Err(e) => {
                            let mut error = link.error;
                            error.set(Some(e));
                        }
                    }
                });
            }
            // The button of the headset: one press opens, the next one closes.
            // The model of the voice commands, loaded now: not while riding.
            let mut commands = voice.commands;
            if device::commands::supported() {
                spawn(async move { commands.set(Some(device::commands::prepare(lang).await)) });
            } else {
                commands.set(Some(Err(String::new())));
            }
            voice::headset(
                move || voice.button(lang, link),
                move || voice.command(lang, trip, link),
            );
        }
        tasks.set(list);
    };
    let stop = move |_| {
        voice.exchange(lang, link, |x| x.back_to_group(lang, device::now_ms()));
        let mut orders = voice.orders;
        orders.set(None);
        for t in tasks.take() {
            t.cancel();
        }
        let mut active = link.group;
        active.set(None);
        source.set(None);
    };

    let mut code = use_signal(String::new);
    let mut join_name = use_signal(String::new);
    let mut join_password = use_signal(String::new);
    let node_part = match node() {
        // The web page asks `b2 web` at once; the app waits for its own node (A7).
        None if cfg!(target_arch = "wasm32") => rsx! {},
        None => rsx! {
            p { class: "note", "{t.node_waiting}" }
        },
        Some(Node::Absent) => rsx! {
            p { class: "note", "{t.no_node}" }
        },
        Some(Node::Failed(cause)) => rsx! {
            p { class: "note", "{t.node_failed} {cause}" }
        },
        Some(Node::Locked) => rsx! {
            form {
                class: "row",
                onsubmit: move |e| {
                    e.prevent_default();
                    spawn(async move {
                        match group::login(code.peek().trim()).await {
                            Ok(()) => ask_node(),
                            Err(e) => {
                        let mut error = link.error;
                        error.set(Some(e));
                    },
                        }
                    });
                },
                input {
                    r#type: "password",
                    placeholder: "{t.access_code}",
                    value: "{code}",
                    oninput: move |e| code.set(e.value()),
                }
                button { r#type: "submit", "{t.connect}" }
            }
        },
        Some(Node::Ready(me)) => rsx! {
            label { class: "row",
                span { "{t.group} ({me.nickname})" }
                select {
                    onchange: move |e| {
                        let v = e.value();
                        chosen.set((!v.is_empty()).then_some(v));
                    },
                    option { value: "", "{t.no_group}" }
                    for (id, name) in groups() {
                        option {
                            key: "{id}",
                            value: "{id}",
                            selected: chosen().as_deref() == Some(id.as_str()),
                            "{name}"
                        }
                    }
                }
            }
            if groups().is_empty() {
                p { class: "note", "{t.join_first}" }
            }
            form {
                class: "row",
                onsubmit: move |e| {
                    e.prevent_default();
                    spawn(async move {
                        let name = join_name.peek().trim().to_string();
                        if name.is_empty() {
                            return;
                        }
                        let password = join_password.peek().clone();
                        let mut error = link.error;
                        if let Err(e) = group::join(&name, &password).await {
                            error.set(Some(e));
                            return;
                        }
                        match group::groups().await {
                            Ok(list) => {
                                groups.set(list);
                                chosen.set(Some(group::channel_name(&name)));
                                join_password.set(String::new());
                            }
                            Err(e) => error.set(Some(e)),
                        }
                    });
                },
                input {
                    placeholder: "{t.group_name}",
                    value: "{join_name}",
                    oninput: move |e| join_name.set(e.value()),
                }
                input {
                    r#type: "password",
                    placeholder: "{t.group_password}",
                    value: "{join_password}",
                    oninput: move |e| join_password.set(e.value()),
                }
                button { r#type: "submit", "{t.join}" }
            }
        },
    };

    let screen = match source() {
        None => rsx! {
            div { class: "welcome",
                h1 { "{t.title}" }
                p { class: "lead", "{t.welcome}" }
                p { class: "consent", "{t.consent}" }
                {node_part}
                button { class: "big", onclick: move |_| start(Source::Gps), "{t.use_gps}" }
                button { class: "quiet", onclick: move |_| start(Source::Demo), "{t.demo}" }
            }
        },
        Some(s) if trip.read().sound_only() => rsx! {
            Riding { lang, trip, now, demo: s == Source::Demo }
        },
        Some(s) => rsx! {
            Stopped { lang, trip, now, demo: s == Source::Demo, on_stop: stop }
        },
    };
    rsx! {
        div { class: "app",
            {screen}
            if let Some(e) = error() {
                p { class: "error", "{e}" }
            }
        }
    }
}

fn speed_text(trip: &Trip) -> String {
    match trip.motion().speed_kmh() {
        Some(k) => format!("{k:.0} km/h"),
        None => "– km/h".to_string(),
    }
}

/// The riding screen: big, readable at a glance, nothing to read or type.
#[component]
fn Riding(lang: Lang, trip: Signal<Trip>, now: Signal<u64>, demo: bool) -> Element {
    let t = texts(lang);
    let mut inbox = use_context::<Voice>().inbox;
    let unread = inbox.read().unread();
    let speed = speed_text(&trip.read());
    rsx! {
        div { class: "riding",
            div { class: "state",
                div { class: "mode", "{t.riding}" }
                div { class: "speed", "{speed}" }
                div { class: "note", "{t.sound_only}" }
                if demo {
                    div { class: "note", "{t.demo_note}" }
                }
            }
            TalkButton { lang, huge: true }
            CommandButton { lang, trip, huge: false }
            button {
                class: "huge",
                onclick: move |_| device::speak(&spoken_guidance(&trip.read(), now(), lang), lang),
                "{t.where_others}"
            }
            if unread > 0 {
                button {
                    class: "big",
                    onclick: move |_| {
                        if let Some(text) = inbox.write().read_unread(lang) {
                            device::speak(&text, lang);
                        }
                    },
                    "{t.read_messages} ({unread})"
                }
            }
            PassengerButton { lang, trip }
        }
    }
}

/// Talk to the group: a button to hold in push to talk, the state of the microphone in
/// open intercom. Nothing without a group.
#[component]
fn TalkButton(lang: Lang, huge: bool) -> Element {
    let t = texts(lang);
    let voice = use_context::<Voice>();
    let link = use_context::<Link>();
    if link.group.read().is_none() {
        return rsx! {};
    }
    let state = voice.exchange.read().state().clone();
    let size = if huge { "huge" } else { "big" };
    let answer = move |_| voice.exchange(lang, link, |x| x.answer(lang, device::now_ms()));
    let back = move |_| voice.exchange(lang, link, |x| x.back_to_group(lang, device::now_ms()));
    let call = match &state {
        State::Group => rsx! {},
        State::Ringing { name, .. } => rsx! {
            div { class: "call ringing", "{name} {t.rings}" }
            button { id: "answer", class: "{size}", onclick: answer, "{t.answer}" }
            button { class: "quiet", onclick: back, "{t.refuse}" }
        },
        State::Calling { name, .. } => rsx! {
            div { class: "call", "{t.calling} {name}…" }
            button { class: "quiet", onclick: back, "{t.cancel}" }
        },
        State::Private { name, .. } => rsx! {
            div { class: "call private", "{t.private} : {name}" }
            button { id: "back", class: "big", onclick: back, "{t.back_to_group}" }
        },
    };
    if voice.orders.read().is_none() || !matches!(state, State::Group | State::Private { .. }) {
        return call;
    }
    let to = match &state {
        State::Private { name, .. } => Some(name.clone()),
        _ => None,
    };
    let talk = voice.talk.read();
    let sending = talk.sending();
    let mode = talk.mode();
    drop(talk);
    let microphone = voice.microphone.read().clone().unwrap_or_default();
    let label = match (mode, sending) {
        (_, true) => t.talking,
        (TalkMode::PushToTalk, false) => t.talk,
        (TalkMode::OpenIntercom, false) => t.intercom_open,
    };
    let label = match (to, mode, sending) {
        (Some(name), TalkMode::PushToTalk, false) => format!("{} {name}", t.talk_to),
        _ => label.to_string(),
    };
    rsx! {
        {call}
        if mode == TalkMode::PushToTalk {
            button {
                id: "talk",
                class: format!("{size} talk{}", if sending { " on" } else { "" }),
                "aria-pressed": "{sending}",
                onpointerdown: move |_| voice.order(Order::Press),
                onpointerup: move |_| voice.order(Order::Release),
                onpointercancel: move |_| voice.order(Order::Release),
                onpointerleave: move |_| voice.order(Order::Release),
                "{label}"
            }
        } else {
            div { id: "talk", class: if sending { "talk-state on" } else { "talk-state" }, "{label}" }
        }
        if !microphone.is_empty() {
            div { class: "note", "{t.microphone} : {microphone}" }
        }
    }
}

#[component]
fn PassengerButton(lang: Lang, trip: Signal<Trip>) -> Element {
    let t = texts(lang);
    let on = trip.read().settings().passenger;
    rsx! {
        button {
            class: if on { "toggle on" } else { "toggle" },
            "aria-pressed": "{on}",
            onclick: move |_| {
                let mut settings = trip.peek().settings().clone();
                settings.passenger = !settings.passenger;
                save_settings(&settings);
                trip.write().set_settings(settings);
            },
            "{t.passenger}"
        }
    }
}

/// The stopped screen: the map, the group and the meeting point.
#[component]
fn Stopped(
    lang: Lang,
    trip: Signal<Trip>,
    now: Signal<u64>,
    demo: bool,
    on_stop: EventHandler<MouseEvent>,
) -> Element {
    let t = texts(lang);
    let link = use_context::<Link>();
    let voice = use_context::<Voice>();
    let mut inbox = voice.inbox;
    // The screen shows the texts: they are seen.
    use_effect(move || {
        if inbox.read().unread() > 0 {
            inbox.write().seen();
        }
    });
    let messages: Vec<_> = inbox.read().items().iter().rev().cloned().collect();
    let in_group = link.group.read().is_some();
    let mut forced = use_signal(|| None::<Mode>);
    let tr = trip.read();
    let mode = match tr.mode() {
        Mode::Riding => t.riding,
        Mode::Stopped => t.stopped,
    };
    let speed = speed_text(&tr);
    let hidden = tr.hidden();
    let guidance = tr.guidance(now());
    let silent: Vec<String> = tr
        .members()
        .iter()
        .filter(|m| m.point.is_none())
        .map(|m| m.name.clone())
        .collect();
    let unverified: Vec<String> = tr
        .members()
        .iter()
        .filter(|m| !m.verified)
        .map(|m| m.name.clone())
        .collect();
    let callable: Vec<(String, String)> = tr
        .members()
        .iter()
        .map(|m| (m.peer.clone(), m.name.clone()))
        .collect();
    let has_meeting = tr.meeting_point().is_some();
    let has_fix = tr.motion().position().is_some();
    drop(tr);

    let mut force = move |m: Option<Mode>| {
        forced.set(m);
        trip.write().force(m);
    };

    rsx! {
        div { class: "stopped",
            header {
                div {
                    h1 { "{t.title}" }
                    div { class: "status",
                        "{mode} · {speed}"
                        if demo {
                            " · {t.demo_note}"
                        }
                    }
                }
                div { class: "tools",
                    PassengerButton { lang, trip }
                    div { class: "segmented",
                        button {
                            class: if forced().is_none() { "on" },
                            onclick: move |_| force(None),
                            "{t.mode_auto}"
                        }
                        button {
                            class: if forced() == Some(Mode::Riding) { "on" },
                            onclick: move |_| force(Some(Mode::Riding)),
                            "{t.riding}"
                        }
                        button {
                            class: if forced() == Some(Mode::Stopped) { "on" },
                            onclick: move |_| force(Some(Mode::Stopped)),
                            "{t.stopped}"
                        }
                    }
                    button {
                        class: if hidden { "toggle on" } else { "toggle" },
                        "aria-pressed": "{hidden}",
                        onclick: move |_| {
                            let hide = !trip.peek().hidden();
                            let out = trip.write().set_hidden(hide, device::now_ms());
                            link.share(out);
                        },
                        if hidden { "{t.hidden}" } else { "{t.hide}" }
                    }
                    button { class: "quiet", onclick: move |e| on_stop.call(e), "{t.stop}" }
                }
            }
            div { class: "body",
                MapPanel { lang, trip }
                aside {
                    h2 { "{t.members}" }
                    if !has_fix {
                        p { class: "note", "{t.waiting_gps}" }
                    } else if guidance.is_empty() && silent.is_empty() {
                        p { class: "note", "{t.nobody}" }
                    }
                    ul { class: "members",
                        for g in guidance {
                            li { key: "{g.name}",
                                span { class: "phrase", "{g.phrase(lang)}" }
                                span { class: "age",
                                    "{age(lang, g.age_ms)}"
                                    if unverified.contains(&g.name) {
                                        " · {t.unverified}"
                                    }
                                }
                            }
                        }
                        for name in silent {
                            li { key: "{name}", class: "silent",
                                span { class: "phrase", "{name}" }
                                span { class: "age", "{t.position_hidden}" }
                            }
                        }
                    }
                    button {
                        class: "big",
                        onclick: move |_| device::speak(&spoken_guidance(&trip.read(), now(), lang), lang),
                        "{t.where_others}"
                    }
                    if has_meeting {
                        button {
                            class: "quiet",
                            onclick: move |_| {
                                let out = trip.write().set_meeting_point(None, "", device::now_ms());
                                link.share(out.ok());
                            },
                            "{t.meeting_cancel}"
                        }
                    } else if has_fix {
                        button {
                            class: "quiet",
                            onclick: move |_| {
                                let here = trip.peek().motion().position();
                                let out = trip.write().set_meeting_point(here, t.meeting_label, device::now_ms());
                                link.share(out.ok());
                            },
                            "{t.meeting_here}"
                        }
                    }
                    if in_group {
                        TalkButton { lang, huge: false }
                        CommandButton { lang, trip, huge: false }
                        if voice.exchange.read().state() == &State::Group {
                            div { class: "call-list",
                                for (peer, name) in callable {
                                    button {
                                        key: "{peer}",
                                        class: "quiet",
                                        onclick: move |_| {
                                            let (peer, name) = (peer.clone(), name.clone());
                                            voice.exchange(lang, link, |x| x.call(lang, &peer, &name, device::now_ms()));
                                        },
                                        "{t.call} {name}"
                                    }
                                }
                            }
                        }
                        h2 { "{t.messages}" }
                        if messages.is_empty() {
                            p { class: "note", "{t.no_messages}" }
                        }
                        ul { class: "messages",
                            for (i, m) in messages.into_iter().enumerate() {
                                li { key: "{i}-{m.t_ms}",
                                    span { class: "author", "{m.author}" }
                                    span { class: "text", "{m.text}" }
                                    span { class: "age", "{age(lang, now().saturating_sub(m.t_ms))}" }
                                }
                            }
                        }
                    }
                    SoundSettings { lang, trip, in_group }
                }
            }
        }
    }
}

/// The offline map of the region, with the rider, the group and the meeting point.
#[component]
fn MapPanel(lang: Lang, trip: Signal<Trip>) -> Element {
    use_drop(map::close);
    use_effect(move || {
        let tr = trip.read();
        let place = |name: &str, p: roadtrip_core::geo::Point| map::Place {
            name: name.to_string(),
            lat: p.lat,
            lon: p.lon,
        };
        map::show(&map::View {
            me: tr.motion().position().map(|p| place("", p)),
            members: tr
                .members()
                .iter()
                .filter_map(|m| m.point.map(|p| place(&m.name, p)))
                .collect(),
            meeting: tr.meeting_point().map(|m| place(&m.name, m.point)),
        });
    });
    // The web page: the rider chooses a region file; the phone app downloads the zone
    // of the ride (docs/map-download.md).
    #[cfg(target_arch = "wasm32")]
    let chooser = {
        let t = texts(lang);
        let mut region = use_signal(|| None::<String>);
        let mut failure = use_signal(|| None::<String>);
        let mut opened = move |result: Result<Option<String>, String>| match result {
            Ok(name) => {
                failure.set(None);
                if name.is_some() {
                    region.set(name);
                }
            }
            Err(e) => failure.set(Some(e)),
        };
        let label = region().unwrap_or_else(|| t.region_none.to_string());
        rsx! {
            div { class: "map-bar",
                span { "{t.region} : {label}" }
                input {
                    id: "region-file",
                    r#type: "file",
                    accept: ".pmtiles",
                    onchange: move |_| {
                        spawn(async move { opened(map::choose("map", "region-file").await) });
                    },
                }
            }
            if region().is_none() {
                p { class: "note", "{t.region_help}" }
            }
            if let Some(e) = failure() {
                p { class: "error", "{e}" }
            }
            div {
                id: "map",
                class: "map",
                onmounted: move |_| {
                    spawn(async move { opened(map::restore("map").await) });
                },
            }
        }
    };
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", roadtrip_check_ios)))]
    let chooser = rsx! {
            crate::map_download::MapDownload { lang, trip }
        div { id: "map", class: "map" }
    };
    // iOS: Apple's map over the area (docs/ios.md, I16 to I21).
    #[cfg(any(target_os = "ios", roadtrip_check_ios))]
    let chooser = {
        let mut failure = use_signal(|| None::<String>);
        // The rider is told before the map shows that it goes without Tor (I16).
        let tor = use_resource(|| async { group::tor().await.unwrap_or(true) });
        let t = texts(lang);
        rsx! {
            if tor() == Some(true) {
                p { class: "note", "{t.map_without_tor}" }
            }
            if let Some(e) = failure() {
                p { class: "error", "{e}" }
            }
            div {
                id: "map",
                class: "map",
                onmounted: move |_| {
                    spawn(async move {
                        if let Err(e) = map::follow("map").await {
                            failure.set(Some(e));
                        }
                    });
                },
            }
        }
    };
    rsx! {
        section { class: "map-panel", {chooser} }
    }
}

/// The settings of the sound: how to talk to the group, what a text does while riding.
#[component]
fn SoundSettings(lang: Lang, trip: Signal<Trip>, in_group: bool) -> Element {
    let t = texts(lang);
    let voice = use_context::<Voice>();
    let settings = trip.read().settings().clone();
    let mut change = move |f: &dyn Fn(&mut Settings)| {
        let mut settings = trip.peek().settings().clone();
        f(&mut settings);
        save_settings(&settings);
        trip.write().set_settings(settings.clone());
        voice.order(Order::Mode(settings));
    };
    let ptt = settings.talk == TalkMode::PushToTalk;
    let read = settings.text_while_riding == TextWhileRiding::ReadAloud;
    rsx! {
        h2 { "{t.settings}" }
        if in_group && !voice::supported() {
            p { class: "note", "{t.no_voice}" }
        }
        div { class: "setting",
            span { "{t.talk_mode}" }
            div { class: "segmented",
                button {
                    class: if ptt { "on" },
                    onclick: move |_| change(&|s| s.talk = TalkMode::PushToTalk),
                    "{t.push_to_talk}"
                }
                button {
                    class: if !ptt { "on" },
                    onclick: move |_| change(&|s| s.talk = TalkMode::OpenIntercom),
                    "{t.open_intercom}"
                }
            }
        }
        div { class: "setting",
            span { "{t.text_riding}" }
            div { class: "segmented",
                button {
                    class: if !read { "on" },
                    onclick: move |_| change(&|s| s.text_while_riding = TextWhileRiding::Sound),
                    "{t.text_sound}"
                }
                button {
                    class: if read { "on" },
                    onclick: move |_| change(&|s| s.text_while_riding = TextWhileRiding::ReadAloud),
                    "{t.text_read}"
                }
            }
        }
    }
}

/// « Voice command »: listens for one command (the next-track button of the headset does
/// the same).
#[component]
fn CommandButton(lang: Lang, trip: Signal<Trip>, huge: bool) -> Element {
    let t = texts(lang);
    let voice = use_context::<Voice>();
    let link = use_context::<Link>();
    if link.group.read().is_none() {
        return rsx! {};
    }
    let state = voice.commands.read().clone();
    let listening = *voice.listening.read();
    let muted = *voice.muted.read();
    rsx! {
        match state {
            None => rsx! {
                div { class: "note", "{t.command} : …" }
            },
            Some(Err(e)) => rsx! {
                div { class: "note", "{t.commands_off}" if !e.is_empty() { " ({e})" } }
            },
            Some(Ok(())) => rsx! {
                button {
                    id: "command",
                    class: format!("{} command{}", if huge { "huge" } else { "big" }, if listening { " on" } else { "" }),
                    onclick: move |_| voice.command(lang, trip, link),
                    if listening { "{t.listening}" } else { "{t.command}" }
                }
            },
        }
        if muted {
            div { class: "note", "{t.muted}" }
        }
    }
}
