// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The phone's voice (`AVSpeechSynthesizer`) and the phone's language.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_avf_audio::{
    AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance,
};
use objc2_foundation::{NSLocale, NSString};

/// The language of the phone, as a tag (« fr-FR »).
pub(crate) fn lang() -> String {
    NSLocale::preferredLanguages()
        .firstObject()
        .map(|l| l.to_string())
        .unwrap_or_default()
}

thread_local! {
    static VOICE: RefCell<Option<Retained<AVSpeechSynthesizer>>> = const { RefCell::new(None) };
}

/// Reads `text` aloud in the language `tag`, after cutting what was being read.
pub(crate) fn speak(_mtm: MainThreadMarker, text: &str, tag: &str) {
    VOICE.with(|v| {
        let mut v = v.borrow_mut();
        let synth = v.get_or_insert_with(|| unsafe { AVSpeechSynthesizer::new() });
        unsafe {
            if synth.isSpeaking() {
                synth.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);
            }
            let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text));
            let voice = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(tag)));
            utterance.setVoice(voice.as_deref());
            synth.speakUtterance(&utterance);
        }
    });
}
