// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The voice commands: Apple's speech recognition, on the device only (I12). The voice
//! never leaves the phone: `requiresOnDeviceRecognition`, and no recognition at all when
//! the phone cannot recognise the language on the device. The sentences of the grammar
//! are only made more likely (`contextualStrings`); the app brings the transcript to the
//! nearest sentence (`roadtrip_core::command::closest`).

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_avf_audio::AVAudioPCMBuffer;
use objc2_foundation::{NSArray, NSError, NSLocale, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};

use crate::audio;
use crate::device::answer;
use crate::reason;

/// Silence after the last words that ends a command.
const SILENCE: Duration = Duration::from_millis(1200);
/// How often the end of a command is looked for.
const TICK_MS: i64 = 200;

/// The recogniser of `tag`, when the phone recognises it on the device.
fn recogniser(tag: &str) -> Result<Retained<SFSpeechRecognizer>, String> {
    let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(tag));
    let r = unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale) }
        .ok_or(reason::SPEECH_UNAVAILABLE)?;
    if !unsafe { r.supportsOnDeviceRecognition() } {
        return Err(reason::SPEECH_UNAVAILABLE.into());
    }
    Ok(r)
}

fn authorised() -> Option<bool> {
    match unsafe { SFSpeechRecognizer::authorizationStatus() } {
        SFSpeechRecognizerAuthorizationStatus::Authorized => Some(true),
        SFSpeechRecognizerAuthorizationStatus::NotDetermined => None,
        _ => Some(false),
    }
}

/// Asks for the speech recognition the first time, checks the language on the device, then
/// answers `commandsPrepare`.
pub(crate) fn prepare(_mtm: MainThreadMarker, tag: &str) {
    let tag = tag.to_string();
    match authorised() {
        Some(granted) => answer_prepare(granted, &tag),
        None => {
            let asked = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
                let granted = status == SFSpeechRecognizerAuthorizationStatus::Authorized;
                let tag = tag.clone();
                DispatchQueue::main().exec_async(move || answer_prepare(granted, &tag));
            });
            unsafe { SFSpeechRecognizer::requestAuthorization(&asked) };
        }
    }
}

fn answer_prepare(granted: bool, tag: &str) {
    let result = if granted {
        recogniser(tag).map(|_| String::new())
    } else {
        Err(reason::SPEECH_REFUSED.into())
    };
    answer("commandsPrepare", result);
}

#[derive(Default)]
struct Heard {
    text: String,
    last: Option<Instant>,
    done: bool,
}

static HEARD: Mutex<Heard> = Mutex::new(Heard {
    text: String::new(),
    last: None,
    done: false,
});

struct Listening {
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    started: Instant,
    longest: Duration,
}

thread_local! {
    static LISTENING: RefCell<Option<Listening>> = const { RefCell::new(None) };
}

/// Listens for one command; answers `commandsListen` with the transcript.
pub(crate) fn listen(_mtm: MainThreadMarker, tag: &str, sentences: Vec<String>, max_ms: u32) {
    if let Err(e) = start(tag, &sentences, max_ms) {
        answer("commandsListen", Err(e));
    }
}

fn start(tag: &str, sentences: &[String], max_ms: u32) -> Result<(), String> {
    if LISTENING.with(|l| l.borrow().is_some()) {
        return Err("already listening".into());
    }
    if authorised() != Some(true) {
        return Err(reason::SPEECH_REFUSED.into());
    }
    let recogniser = recogniser(tag)?;
    let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
    let strings: Vec<Retained<NSString>> = sentences
        .iter()
        .filter(|s| !s.starts_with('['))
        .map(|s| NSString::from_str(s))
        .collect();
    unsafe {
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(true);
        request.setContextualStrings(&NSArray::from_retained_slice(&strings));
    }
    *HEARD.lock().unwrap_or_else(|e| e.into_inner()) = Heard::default();
    let on_result = RcBlock::new(
        |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            let mut h = HEARD.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: the pointers are null or valid for the call.
            if let Some(result) = unsafe { result.as_ref() } {
                h.text = unsafe { result.bestTranscription().formattedString() }.to_string();
                h.last = Some(Instant::now());
                h.done |= unsafe { result.isFinal() };
            }
            if unsafe { error.as_ref() }.is_some() {
                h.done = true;
            }
        },
    );
    let task = unsafe { recogniser.recognitionTaskWithRequest_resultHandler(&request, &on_result) };
    let feed = request.clone();
    audio::listen(Box::new(move |buffer: &AVAudioPCMBuffer| unsafe {
        feed.appendAudioPCMBuffer(buffer);
    }))
    .inspect_err(|_| unsafe { task.cancel() })?;
    LISTENING.with(|l| {
        *l.borrow_mut() = Some(Listening {
            request,
            task,
            started: Instant::now(),
            longest: Duration::from_millis(max_ms.into()),
        })
    });
    tick();
    Ok(())
}

/// Looks for the end of the command, every [`TICK_MS`].
fn tick() {
    let when = DispatchTime::NOW.time(TICK_MS * 1_000_000);
    let _ = DispatchQueue::main().after(when, || {
        let over = LISTENING.with(|l| {
            let l = l.borrow();
            let l = l.as_ref()?;
            let h = HEARD.lock().unwrap_or_else(|e| e.into_inner());
            let silent = h.last.is_some_and(|t| t.elapsed() >= SILENCE);
            Some(h.done || silent || l.started.elapsed() >= l.longest)
        });
        match over {
            Some(true) => finish(),
            Some(false) => tick(),
            None => {}
        }
    });
}

fn finish() {
    let Some(l) = LISTENING.with(|l| l.borrow_mut().take()) else {
        return;
    };
    audio::unlisten();
    unsafe {
        l.request.endAudio();
        l.task.cancel();
    }
    let text = std::mem::take(&mut HEARD.lock().unwrap_or_else(|e| e.into_inner()).text);
    answer("commandsListen", Ok(text));
}
