// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings of Roadtrip, with their default values. No value is fixed in the code:
//! each one is a setting.

use serde::{Deserialize, Serialize};

use crate::motion::{Mode, MotionSettings};

/// How a rider speaks to the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TalkMode {
    /// The rider pushes the button of the headset or of the handlebar to speak.
    PushToTalk,
    /// The microphone sends only when the rider speaks.
    OpenIntercom,
}

/// What happens when a text arrives while riding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextWhileRiding {
    /// A sound.
    Sound,
    /// The text is read aloud.
    ReadAloud,
}

/// The settings of Roadtrip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub motion: MotionSettings,
    pub talk: TalkMode,
    pub text_while_riding: TextWhileRiding,
    /// A passenger lifts the « sound only » limit while riding.
    pub passenger: bool,
    /// Seconds between two positions sent while riding.
    pub position_every_riding_s: u32,
    /// Seconds between two positions sent when stopped.
    pub position_every_stopped_s: u32,
    /// Seconds between two spoken guidances while riding; `None`: on request only.
    pub guidance_every_s: Option<u32>,
    /// A member's position older than this is not used for the guidance, in seconds.
    pub position_max_age_s: u32,
    /// Lowered level of the group voice during a private exchange, 0 (muted) to 1.
    pub group_level_in_private: f32,
    /// The metrology log (on the device only).
    pub metrology: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            motion: MotionSettings::default(),
            talk: TalkMode::PushToTalk,
            text_while_riding: TextWhileRiding::Sound,
            passenger: false,
            position_every_riding_s: 30,
            position_every_stopped_s: 300,
            guidance_every_s: None,
            position_max_age_s: 600,
            group_level_in_private: 0.3,
            metrology: true,
        }
    }
}

impl Settings {
    /// Seconds between two positions sent in `mode`.
    pub fn position_every_s(&self, mode: Mode) -> u32 {
        match mode {
            Mode::Riding => self.position_every_riding_s,
            Mode::Stopped => self.position_every_stopped_s,
        }
    }

    /// True when the screen shows only the riding screen (sound only).
    pub fn sound_only(&self, mode: Mode) -> bool {
        mode == Mode::Riding && !self.passenger
    }

    /// True when a position is to be sent now: none was sent yet, or the interval of the
    /// mode has passed, or the mode changed since the last one.
    pub fn position_due(&self, mode: Mode, last: Option<(u64, Mode)>, now_ms: u64) -> bool {
        match last {
            None => true,
            Some((_, m)) if m != mode => true,
            Some((t, _)) => {
                now_ms.saturating_sub(t) >= u64::from(self.position_every_s(mode)) * 1000
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_passenger() {
        let s = Settings::default();
        assert_eq!(s.position_every_riding_s, 30);
        assert_eq!(s.motion.threshold_kmh, 10.0);
        assert_eq!(s.talk, TalkMode::PushToTalk);
        assert!(s.sound_only(Mode::Riding));
        assert!(!s.sound_only(Mode::Stopped));
        let passenger = Settings {
            passenger: true,
            ..s
        };
        assert!(!passenger.sound_only(Mode::Riding));
    }

    #[test]
    fn position_schedule() {
        let s = Settings::default();
        assert!(s.position_due(Mode::Riding, None, 0));
        assert!(!s.position_due(Mode::Riding, Some((0, Mode::Riding)), 29_000));
        assert!(s.position_due(Mode::Riding, Some((0, Mode::Riding)), 30_000));
        assert!(s.position_due(Mode::Stopped, Some((0, Mode::Riding)), 1_000));
        assert!(!s.position_due(Mode::Stopped, Some((0, Mode::Stopped)), 299_000));
    }
}
