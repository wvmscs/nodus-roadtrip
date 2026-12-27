// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The group voice while riding: when the microphone sends to the group.
//!
//! The device gives every frame of the microphone (64 ms of AAC, the format of B2's live
//! voice) with its level. [`Talk`] says when to open a voice message to the group, which
//! frames to send, and when to close it:
//!
//! - **push to talk**: while the rider holds the button of the screen, of the headset or of
//!   the handlebar ([`Talk::press`], [`Talk::release`], or [`Talk::toggle`] for a button
//!   that gives one press only);
//! - **open intercom**: when the rider speaks. The microphone opens after a few frames of
//!   voice in a row, with the frames just before (the first syllable is not cut), and
//!   closes after a silence.
//!
//! The device plays [`Earcon::TalkStart`] and [`Earcon::TalkEnd`] in push to talk: the
//! rider hears that the microphone is open. In open intercom, sounds at each sentence
//! would be noise: none.

use std::collections::VecDeque;

use crate::command::Earcon;
use crate::settings::{IntercomSettings, TalkMode};

/// Duration of one frame of B2's live voice (1024 samples at 16 kHz), in ms.
pub const FRAME_MS: u32 = air::FRAME_SAMPLES * 1000 / air::SAMPLE_RATE;

/// The voice on the air: the format of B2's live voice, the same for every rider (web
/// page and phones), so that all the riders of a group hear each other. The device's
/// encoder and decoder take their settings from here.
pub mod air {
    /// AAC-LC: the « audio object type » 2 of MPEG-4 audio.
    pub const AAC_OBJECT_TYPE: u8 = 2;
    /// The WebCodecs name of AAC-LC.
    pub const WEB_CODEC: &str = "mp4a.40.2";
    /// The Android (`MediaCodec`) name of AAC.
    pub const ANDROID_MIME: &str = "audio/mp4a-latm";
    pub const SAMPLE_RATE: u32 = 16_000;
    pub const CHANNELS: u8 = 1;
    pub const BIT_RATE: u32 = 16_000;
    /// Samples in one frame (one raw AAC frame, no ADTS header).
    pub const FRAME_SAMPLES: u32 = 1024;

    /// The index of a sampling rate in the table of MPEG-4 audio.
    const fn rate_index(rate: u32) -> u8 {
        match rate {
            96_000 => 0,
            88_200 => 1,
            64_000 => 2,
            48_000 => 3,
            44_100 => 4,
            32_000 => 5,
            24_000 => 6,
            22_050 => 7,
            16_000 => 8,
            12_000 => 9,
            11_025 => 10,
            8_000 => 11,
            _ => 15,
        }
    }

    /// The AudioSpecificConfig that sets up a decoder for these frames (WebCodecs
    /// `description`, Android `csd-0`): 5 bits of object type, 4 bits of sampling index, 4
    /// bits of channels, 3 bits at zero.
    pub const fn audio_specific_config() -> [u8; 2] {
        let bits: u16 = ((AAC_OBJECT_TYPE as u16) << 11)
            | ((rate_index(SAMPLE_RATE) as u16) << 7)
            | ((CHANNELS as u16) << 3);
        bits.to_be_bytes()
    }
}

/// What the device does with the microphone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TalkOut<F> {
    /// Open a voice message to the group.
    Open,
    /// Send this frame in the open voice message.
    Frame(F),
    /// Close the voice message.
    Close,
    /// Play this sound to the rider.
    Sound(Earcon),
}

/// When the microphone sends to the group. `F` is a frame, as the device holds it.
#[derive(Clone, Debug)]
pub struct Talk<F> {
    mode: TalkMode,
    intercom: IntercomSettings,
    /// The message to the group is open.
    sending: bool,
    /// Push to talk: the button is held.
    pressed: bool,
    /// Open intercom: frames of voice in a row, and time of silence since the last one.
    loud: u8,
    quiet_ms: u32,
    preroll: VecDeque<F>,
}

impl<F> Talk<F> {
    pub fn new(mode: TalkMode, intercom: IntercomSettings) -> Self {
        Talk {
            mode,
            intercom,
            sending: false,
            pressed: false,
            loud: 0,
            quiet_ms: 0,
            preroll: VecDeque::new(),
        }
    }

    pub fn mode(&self) -> TalkMode {
        self.mode
    }

    /// True while the microphone sends to the group.
    pub fn sending(&self) -> bool {
        self.sending
    }

    /// True when the device must give the frames of the microphone: while the button is
    /// held in push to talk, always in open intercom.
    pub fn listening(&self) -> bool {
        match self.mode {
            TalkMode::PushToTalk => self.pressed,
            TalkMode::OpenIntercom => true,
        }
    }

    /// Changes the mode; an open message is closed.
    pub fn set_mode(&mut self, mode: TalkMode, intercom: IntercomSettings) -> Vec<TalkOut<F>> {
        let out = self.stop();
        *self = Talk::new(mode, intercom);
        out
    }

    /// The button is pushed (push to talk).
    pub fn press(&mut self) -> Vec<TalkOut<F>> {
        if self.mode != TalkMode::PushToTalk || self.pressed {
            return Vec::new();
        }
        self.pressed = true;
        self.sending = true;
        vec![TalkOut::Sound(Earcon::TalkStart), TalkOut::Open]
    }

    /// The button is released (push to talk).
    pub fn release(&mut self) -> Vec<TalkOut<F>> {
        if self.mode != TalkMode::PushToTalk || !self.pressed {
            return Vec::new();
        }
        self.pressed = false;
        self.sending = false;
        vec![TalkOut::Close, TalkOut::Sound(Earcon::TalkEnd)]
    }

    /// A button that gives one press only (the headset's): the first press opens, the
    /// next one closes.
    pub fn toggle(&mut self) -> Vec<TalkOut<F>> {
        if self.pressed {
            self.release()
        } else {
            self.press()
        }
    }

    /// Closes what is open: end of the trip, change of group, the app goes away.
    pub fn stop(&mut self) -> Vec<TalkOut<F>> {
        match self.mode {
            TalkMode::PushToTalk => self.release(),
            TalkMode::OpenIntercom => {
                self.loud = 0;
                self.quiet_ms = 0;
                self.preroll.clear();
                if std::mem::take(&mut self.sending) {
                    vec![TalkOut::Close]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// One frame of the microphone, with its level in dB below full scale.
    pub fn frame(&mut self, aac: F, level_db: f32) -> Vec<TalkOut<F>> {
        match self.mode {
            TalkMode::PushToTalk if self.sending => vec![TalkOut::Frame(aac)],
            TalkMode::PushToTalk => Vec::new(),
            TalkMode::OpenIntercom => self.intercom_frame(aac, level_db),
        }
    }

    fn intercom_frame(&mut self, aac: F, level_db: f32) -> Vec<TalkOut<F>> {
        let voice = level_db >= self.intercom.threshold_db;
        if self.sending {
            let mut out = vec![TalkOut::Frame(aac)];
            if voice {
                self.quiet_ms = 0;
            } else {
                self.quiet_ms += FRAME_MS;
                if self.quiet_ms >= self.intercom.hangover_ms {
                    self.sending = false;
                    self.quiet_ms = 0;
                    self.loud = 0;
                    out.push(TalkOut::Close);
                }
            }
            return out;
        }
        self.preroll.push_back(aac);
        let keep =
            usize::from(self.intercom.preroll_frames) + usize::from(self.intercom.attack_frames);
        while self.preroll.len() > keep.max(1) {
            self.preroll.pop_front();
        }
        self.loud = if voice {
            self.loud.saturating_add(1)
        } else {
            0
        };
        if self.loud < self.intercom.attack_frames.max(1) {
            return Vec::new();
        }
        self.sending = true;
        self.quiet_ms = 0;
        let mut out = vec![TalkOut::Open];
        out.extend(self.preroll.drain(..).map(TalkOut::Frame));
        out
    }
}

/// The level of a frame of samples (-1 to 1), in dB below full scale; -100 for silence.
pub fn level_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -100.0;
    }
    let mean: f32 = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    if mean <= 1e-10 {
        return -100.0;
    }
    (10.0 * mean.log10()).max(-100.0)
}

/// One tone of a sound: a frequency (Hz) for a duration (ms); 0 Hz is a pause.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub hz: f32,
    pub ms: u16,
}

impl Earcon {
    /// The tones of the sound, the same on every device. Short and distinct: rising for
    /// an opening, falling for a closing, two notes for a text.
    pub fn tones(self) -> &'static [Tone] {
        match self {
            Earcon::TalkStart => &[Tone { hz: 660.0, ms: 60 }, Tone { hz: 990.0, ms: 90 }],
            Earcon::TalkEnd => &[Tone { hz: 990.0, ms: 60 }, Tone { hz: 660.0, ms: 90 }],
            Earcon::Text => &[
                Tone { hz: 880.0, ms: 80 },
                Tone { hz: 0.0, ms: 60 },
                Tone { hz: 880.0, ms: 80 },
            ],
            Earcon::Group => &[Tone { hz: 523.0, ms: 80 }, Tone { hz: 784.0, ms: 120 }],
            Earcon::Private => &[Tone { hz: 784.0, ms: 80 }, Tone { hz: 523.0, ms: 120 }],
            Earcon::BackToGroup => &[
                Tone { hz: 523.0, ms: 60 },
                Tone { hz: 659.0, ms: 60 },
                Tone { hz: 784.0, ms: 100 },
            ],
            Earcon::Answer => &[Tone { hz: 659.0, ms: 150 }],
            Earcon::Listen => &[Tone { hz: 880.0, ms: 50 }, Tone { hz: 1175.0, ms: 70 }],
            Earcon::Ring => &[
                Tone { hz: 740.0, ms: 120 },
                Tone { hz: 587.0, ms: 120 },
                Tone { hz: 0.0, ms: 120 },
                Tone { hz: 740.0, ms: 120 },
                Tone { hz: 587.0, ms: 120 },
            ],
            Earcon::Guidance => &[Tone { hz: 440.0, ms: 100 }],
            Earcon::Read => &[Tone { hz: 587.0, ms: 100 }],
            Earcon::Silence => &[Tone { hz: 330.0, ms: 150 }],
            Earcon::Hidden => &[Tone { hz: 392.0, ms: 80 }, Tone { hz: 294.0, ms: 120 }],
            Earcon::NotUnderstood => &[Tone { hz: 220.0, ms: 200 }],
            Earcon::Question => &[Tone { hz: 587.0, ms: 80 }, Tone { hz: 698.0, ms: 140 }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_format_is_aac_lc_16_khz_mono() {
        // The AudioSpecificConfig the web page used before these constants: 0x14 0x08.
        assert_eq!(air::audio_specific_config(), [0x14, 0x08]);
        assert_eq!(FRAME_MS, 64);
    }

    fn frames(out: &[TalkOut<Vec<u8>>]) -> usize {
        out.iter()
            .filter(|o| matches!(o, TalkOut::Frame(_)))
            .count()
    }

    #[test]
    fn push_to_talk_sends_while_held() {
        let mut talk: Talk<Vec<u8>> = Talk::new(TalkMode::PushToTalk, IntercomSettings::default());
        assert!(!talk.listening());
        assert!(
            talk.frame(vec![1], -10.0).is_empty(),
            "nothing before the press"
        );
        assert_eq!(
            talk.press(),
            vec![TalkOut::Sound(Earcon::TalkStart), TalkOut::Open]
        );
        assert!(talk.listening());
        assert_eq!(talk.frame(vec![1], -90.0), vec![TalkOut::Frame(vec![1])]);
        assert_eq!(
            talk.release(),
            vec![TalkOut::Close, TalkOut::Sound(Earcon::TalkEnd)]
        );
        assert!(talk.release().is_empty());
        // The headset's button: one press opens, the next closes.
        assert!(talk.toggle().contains(&TalkOut::Open));
        assert!(talk.toggle().contains(&TalkOut::Close));
    }

    #[test]
    fn open_intercom_opens_on_voice_and_closes_after_silence() {
        let settings = IntercomSettings::default();
        let mut talk: Talk<Vec<u8>> = Talk::new(TalkMode::OpenIntercom, settings);
        assert!(talk.listening());
        assert!(talk.press().is_empty(), "no button in open intercom");
        // Silence, then a short noise (one frame): nothing goes out.
        for i in 0..5 {
            assert!(talk.frame(vec![i], -70.0).is_empty());
        }
        assert!(talk.frame(vec![5], -20.0).is_empty());
        assert!(talk.frame(vec![6], -70.0).is_empty());
        // Two frames of voice: open, with the frames before.
        assert!(talk.frame(vec![7], -20.0).is_empty());
        let out = talk.frame(vec![8], -20.0);
        assert_eq!(out[0], TalkOut::Open);
        assert_eq!(frames(&out), 5, "3 frames before + 2 of voice");
        assert_eq!(out.last(), Some(&TalkOut::Frame(vec![8])));
        assert!(talk.sending());
        // A pause shorter than 800 ms keeps it open; a longer one closes it.
        let mut closed_after = None;
        for i in 0..20u32 {
            let out = talk.frame(vec![9], -70.0);
            assert_eq!(frames(&out), 1);
            if out.contains(&TalkOut::Close) {
                closed_after = Some((i + 1) * FRAME_MS);
                break;
            }
        }
        assert_eq!(closed_after, Some(832));
        assert!(!talk.sending());
        assert!(talk.stop().is_empty());
    }

    #[test]
    fn levels_and_sounds() {
        assert_eq!(level_db(&[]), -100.0);
        assert_eq!(level_db(&[0.0; 1024]), -100.0);
        assert!((level_db(&[1.0; 16]) - 0.0).abs() < 1e-4);
        assert!((level_db(&[0.1; 16]) + 20.0).abs() < 1e-3);
        assert_ne!(Earcon::TalkStart.tones(), Earcon::TalkEnd.tones());
        assert!(Earcon::Text.tones().iter().all(|t| t.ms <= 200));
    }
}
