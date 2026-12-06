// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The private exchange with one member, and the way back to the group.
//!
//! - « Private Paul »: the rider calls Paul ([`Exchange::call`]). Paul hears that the rider
//!   calls, and takes the call with the headset button or « answer » ([`Exchange::answer`]).
//! - During the private exchange, the microphone goes to Paul only, and the group voice is
//!   lowered ([`Exchange::group_level`]).
//! - « Back to group », or Paul ending the exchange, goes back to the group, with its own
//!   sound ([`Exchange::back_to_group`]).
//! - A call that nobody takes ends after a time (setting `call_timeout_s`).
//!
//! The steps of the call travel in the group as Roadtrip's data ([`Message::Call`]); the
//! voice goes privately, end-to-end encrypted by B2.

use crate::command::Earcon;
use crate::settings::Settings;
use crate::wire::{Message, Signal};
use crate::Lang;

/// Where the rider's voice goes, and what the rider hears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The group.
    Group,
    /// The rider calls this member and waits.
    Calling {
        peer: String,
        name: String,
        since_ms: u64,
    },
    /// This member calls the rider.
    Ringing {
        peer: String,
        name: String,
        since_ms: u64,
    },
    /// A private exchange with this member.
    Private { peer: String, name: String },
}

/// What the device does.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Give this message to the group.
    Send(Message),
    /// Play this sound.
    Sound(Earcon),
    /// Read this sentence aloud.
    Say(String),
}

/// The private exchange of the rider.
#[derive(Clone, Debug)]
pub struct Exchange {
    state: State,
    timeout_ms: u64,
    level: f32,
}

impl Exchange {
    pub fn new(settings: &Settings) -> Self {
        Exchange {
            state: State::Group,
            timeout_ms: u64::from(settings.call_timeout_s) * 1000,
            level: settings.group_level_in_private.clamp(0.0, 1.0),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The member the rider's voice goes to; `None`: the group. Only during a private
    /// exchange: while a call rings, the microphone stays closed.
    pub fn private_peer(&self) -> Option<&str> {
        match &self.state {
            State::Private { peer, .. } => Some(peer),
            _ => None,
        }
    }

    /// The microphone is free: no call that rings or waits.
    pub fn can_talk(&self) -> bool {
        matches!(self.state, State::Group | State::Private { .. })
    }

    /// The level of the group voice, 0 to 1: lowered during a private exchange.
    pub fn group_level(&self) -> f32 {
        match self.state {
            State::Group => 1.0,
            _ => self.level,
        }
    }

    /// « Private Paul ».
    pub fn call(&mut self, lang: Lang, peer: &str, name: &str, now_ms: u64) -> Vec<Step> {
        let mut steps = self.end(lang, now_ms, false);
        self.state = State::Calling {
            peer: peer.to_string(),
            name: name.to_string(),
            since_ms: now_ms,
        };
        steps.extend([
            send(peer, Signal::Call, now_ms),
            Step::Sound(Earcon::Private),
            Step::Say(phrase(lang, Phrase::Calling, name)),
        ]);
        steps
    }

    /// « Answer », or the headset button while a call rings.
    pub fn answer(&mut self, lang: Lang, now_ms: u64) -> Vec<Step> {
        let State::Ringing { peer, name, .. } = &self.state else {
            return Vec::new();
        };
        let (peer, name) = (peer.clone(), name.clone());
        let steps = vec![
            send(&peer, Signal::Answer, now_ms),
            Step::Sound(Earcon::Answer),
            Step::Say(phrase(lang, Phrase::Private, &name)),
        ];
        self.state = State::Private { peer, name };
        steps
    }

    /// « Back to group »: ends the private exchange, refuses or cancels a call.
    pub fn back_to_group(&mut self, lang: Lang, now_ms: u64) -> Vec<Step> {
        self.end(lang, now_ms, true)
    }

    fn end(&mut self, lang: Lang, now_ms: u64, say: bool) -> Vec<Step> {
        let peer = match std::mem::replace(&mut self.state, State::Group) {
            State::Group => return Vec::new(),
            State::Calling { peer, .. }
            | State::Ringing { peer, .. }
            | State::Private { peer, .. } => peer,
        };
        let mut steps = vec![send(&peer, Signal::Hangup, now_ms)];
        if say {
            steps.push(Step::Sound(Earcon::BackToGroup));
            steps.push(Step::Say(phrase(lang, Phrase::BackToGroup, "")));
        }
        steps
    }

    /// A step of a private exchange received in the group, from `peer`. `me` is the
    /// rider's peer: a step for another member is ignored, as is a step older than the
    /// call timeout.
    #[allow(clippy::too_many_arguments)]
    pub fn on_signal(
        &mut self,
        lang: Lang,
        me: &str,
        peer: &str,
        name: &str,
        to: &str,
        signal: Signal,
        t_ms: u64,
        now_ms: u64,
    ) -> Vec<Step> {
        if to != me || now_ms.saturating_sub(t_ms) > self.timeout_ms {
            return Vec::new();
        }
        let with = |state: &State| match state {
            State::Group => None,
            State::Calling { peer, .. }
            | State::Ringing { peer, .. }
            | State::Private { peer, .. } => Some(peer.clone()),
        };
        let current = with(&self.state);
        match signal {
            Signal::Call if current.is_none() => {
                self.state = State::Ringing {
                    peer: peer.to_string(),
                    name: name.to_string(),
                    since_ms: now_ms,
                };
                vec![
                    Step::Sound(Earcon::Ring),
                    Step::Say(phrase(lang, Phrase::Rings, name)),
                ]
            }
            // Busy with another member: the caller hears that nobody takes the call.
            Signal::Call if current.as_deref() != Some(peer) => {
                vec![send(peer, Signal::Hangup, now_ms)]
            }
            Signal::Answer if matches!(&self.state, State::Calling { peer: p, .. } if p == peer) => {
                self.state = State::Private {
                    peer: peer.to_string(),
                    name: name.to_string(),
                };
                vec![
                    Step::Sound(Earcon::Answer),
                    Step::Say(phrase(lang, Phrase::Private, name)),
                ]
            }
            Signal::Hangup if current.as_deref() == Some(peer) => {
                let calling = matches!(self.state, State::Calling { .. });
                self.state = State::Group;
                let why = if calling {
                    Phrase::NoAnswer
                } else {
                    Phrase::BackToGroup
                };
                vec![
                    Step::Sound(Earcon::BackToGroup),
                    Step::Say(phrase(lang, why, name)),
                ]
            }
            _ => Vec::new(),
        }
    }

    /// The clock: a call that nobody takes ends.
    pub fn tick(&mut self, lang: Lang, now_ms: u64) -> Vec<Step> {
        let (since, calling, name) = match &self.state {
            State::Calling { since_ms, name, .. } => (*since_ms, true, name.clone()),
            State::Ringing { since_ms, name, .. } => (*since_ms, false, name.clone()),
            _ => return Vec::new(),
        };
        if now_ms.saturating_sub(since) < self.timeout_ms {
            return Vec::new();
        }
        let mut steps = self.end(lang, now_ms, false);
        steps.push(Step::Sound(Earcon::BackToGroup));
        let why = if calling {
            Phrase::NoAnswer
        } else {
            Phrase::Missed
        };
        steps.push(Step::Say(phrase(lang, why, &name)));
        steps
    }
}

fn send(peer: &str, signal: Signal, now_ms: u64) -> Step {
    Step::Send(Message::Call {
        t_ms: now_ms,
        to: peer.to_string(),
        signal,
    })
}

enum Phrase {
    Calling,
    Rings,
    Private,
    BackToGroup,
    NoAnswer,
    Missed,
}

fn phrase(lang: Lang, p: Phrase, name: &str) -> String {
    let name = name.split('#').next().unwrap_or(name);
    match (lang, p) {
        (Lang::Fr, Phrase::Calling) => format!("Appel de {name}"),
        (Lang::En, Phrase::Calling) => format!("Calling {name}"),
        (Lang::Fr, Phrase::Rings) => format!("{name} appelle"),
        (Lang::En, Phrase::Rings) => format!("{name} calls"),
        (Lang::Fr, Phrase::Private) => format!("Privé {name}"),
        (Lang::En, Phrase::Private) => format!("Private {name}"),
        (Lang::Fr, Phrase::BackToGroup) => "Retour au groupe".into(),
        (Lang::En, Phrase::BackToGroup) => "Back to the group".into(),
        (Lang::Fr, Phrase::NoAnswer) => format!("{name} ne répond pas. Retour au groupe"),
        (Lang::En, Phrase::NoAnswer) => format!("{name} does not answer. Back to the group"),
        (Lang::Fr, Phrase::Missed) => format!("Appel manqué de {name}"),
        (Lang::En, Phrase::Missed) => format!("Missed call from {name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(steps: &[Step]) -> Option<(String, Signal)> {
        steps.iter().find_map(|s| match s {
            Step::Send(Message::Call { to, signal, .. }) => Some((to.clone(), *signal)),
            _ => None,
        })
    }

    #[test]
    fn a_call_taken_then_back_to_the_group() {
        let s = Settings::default();
        let (mut a, mut b) = (Exchange::new(&s), Exchange::new(&s));
        let out = a.call(Lang::Fr, "bb", "Léa#bb", 1_000);
        assert_eq!(signal(&out), Some(("bb".into(), Signal::Call)));
        assert!(out.contains(&Step::Say("Appel de Léa".into())));
        assert!(!a.can_talk(), "the microphone waits for the answer");

        let ring = b.on_signal(
            Lang::Fr,
            "bb",
            "aa",
            "Paul",
            "bb",
            Signal::Call,
            1_000,
            1_200,
        );
        assert!(ring.contains(&Step::Sound(Earcon::Ring)));
        assert!(ring.contains(&Step::Say("Paul appelle".into())));

        let taken = b.answer(Lang::Fr, 2_000);
        assert_eq!(signal(&taken), Some(("aa".into(), Signal::Answer)));
        assert_eq!(b.private_peer(), Some("aa"));
        assert!(b.group_level() < 1.0, "the group is lowered");

        a.on_signal(
            Lang::Fr,
            "aa",
            "bb",
            "Léa",
            "aa",
            Signal::Answer,
            2_000,
            2_100,
        );
        assert_eq!(a.private_peer(), Some("bb"));
        assert!(a.can_talk());

        let back = a.back_to_group(Lang::Fr, 9_000);
        assert_eq!(signal(&back), Some(("bb".into(), Signal::Hangup)));
        assert!(back.contains(&Step::Sound(Earcon::BackToGroup)));
        assert_eq!(a.state(), &State::Group);
        assert_eq!(a.group_level(), 1.0);

        let end = b.on_signal(
            Lang::Fr,
            "bb",
            "aa",
            "Paul",
            "bb",
            Signal::Hangup,
            9_000,
            9_100,
        );
        assert!(end.contains(&Step::Say("Retour au groupe".into())));
        assert_eq!(b.state(), &State::Group);
    }

    #[test]
    fn others_steps_old_steps_busy_and_timeout() {
        let s = Settings::default();
        let mut b = Exchange::new(&s);
        // For another member.
        assert!(b
            .on_signal(Lang::En, "bb", "aa", "Paul", "cc", Signal::Call, 0, 0)
            .is_empty());
        // Older than the timeout.
        assert!(b
            .on_signal(Lang::En, "bb", "aa", "Paul", "bb", Signal::Call, 0, 31_000)
            .is_empty());
        b.on_signal(
            Lang::En,
            "bb",
            "aa",
            "Paul",
            "bb",
            Signal::Call,
            40_000,
            40_000,
        );
        // A second caller while it rings: refused.
        let busy = b.on_signal(
            Lang::En,
            "bb",
            "dd",
            "Max",
            "bb",
            Signal::Call,
            41_000,
            41_000,
        );
        assert_eq!(signal(&busy), Some(("dd".into(), Signal::Hangup)));
        // Nobody takes it.
        assert!(b.tick(Lang::En, 50_000).is_empty());
        let missed = b.tick(Lang::En, 70_000);
        assert_eq!(signal(&missed), Some(("aa".into(), Signal::Hangup)));
        assert!(missed.contains(&Step::Say("Missed call from Paul".into())));
        assert_eq!(b.state(), &State::Group);

        let mut a = Exchange::new(&s);
        a.call(Lang::En, "bb", "Léa", 0);
        let none = a.tick(Lang::En, 30_000);
        assert!(none.contains(&Step::Say("Léa does not answer. Back to the group".into())));
    }
}
