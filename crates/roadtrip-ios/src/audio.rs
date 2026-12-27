// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The sound: the audio session with the Bluetooth headset, the microphone (for the voice
//! and for the voice commands at once), the AAC-LC encoder and decoder of the voice on
//! the air (`roadtrip_core::voice::air`), the playback and the short sounds.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{null_mut, NonNull};
use std::sync::Mutex;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{AllocAnyThread, MainThreadMarker, Message};
use objc2_avf_audio::{
    AVAudioBuffer, AVAudioCommonFormat, AVAudioCompressedBuffer, AVAudioConverter,
    AVAudioConverterInputStatus, AVAudioConverterOutputStatus, AVAudioEngine, AVAudioFormat,
    AVAudioInputNode, AVAudioMixing, AVAudioPCMBuffer, AVAudioPacketCount, AVAudioPlayerNode,
    AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayAndRecord,
    AVAudioSessionModeVoiceChat, AVAudioSessionPortBluetoothHFP, AVAudioSessionRecordPermission,
    AVAudioTime,
};
use objc2_core_audio_types::{AudioStreamBasicDescription, AudioStreamPacketDescription};
use objc2_foundation::NSData;
use roadtrip_core::voice::air;

use crate::device::{answer, events};
use crate::reason;

/// `kAudioFormatMPEG4AAC` ('aac ').
const FORMAT_AAC: u32 = u32::from_be_bytes(*b"aac ");
/// `kMPEG4Object_AAC_LC`, as the format's flags of AAC.
const AAC_LC: u32 = air::AAC_OBJECT_TYPE as u32;
/// Frames decoded before a voice starts to play, against the network's jitter.
const JITTER_FRAMES: u32 = 3;
/// Level of the short sounds (0 to 1).
const EARCON_LEVEL: f32 = 0.25;

/// The audio session: play and record, voice chat (echo cancelling), the Bluetooth headset
/// (HFP) when one is connected, otherwise the loudspeaker (I10).
fn session_start() -> Result<(), String> {
    let session = unsafe { AVAudioSession::sharedInstance() };
    let category = unsafe { AVAudioSessionCategoryPlayAndRecord }.ok_or("no audio session")?;
    let mode = unsafe { AVAudioSessionModeVoiceChat }.ok_or("no audio session")?;
    unsafe {
        session
            .setCategory_mode_options_error(
                category,
                mode,
                AVAudioSessionCategoryOptions::AllowBluetoothHFP
                    | AVAudioSessionCategoryOptions::DefaultToSpeaker,
            )
            .map_err(|e| e.localizedDescription().to_string())?;
        session
            .setActive_error(true)
            .map_err(|e| e.localizedDescription().to_string())
    }
}

/// The name of the Bluetooth headset that the session uses, if any.
fn headset_name() -> String {
    let session = unsafe { AVAudioSession::sharedInstance() };
    let Some(hfp) = (unsafe { AVAudioSessionPortBluetoothHFP }) else {
        return String::new();
    };
    let route = unsafe { session.currentRoute() };
    for port in unsafe { route.inputs() }.iter() {
        if unsafe { port.portType() }.isEqualToString(hfp) {
            return unsafe { port.portName() }.to_string();
        }
    }
    String::new()
}

// The permission calls of the session are deprecated from iOS 17, but iOS 15 has no
// AVAudioApplication: these are the calls every version has (I13).
#[allow(deprecated)]
fn mic_granted() -> Option<bool> {
    match unsafe { AVAudioSession::sharedInstance().recordPermission() } {
        AVAudioSessionRecordPermission::Granted => Some(true),
        AVAudioSessionRecordPermission::Undetermined => None,
        _ => Some(false),
    }
}

/// Asks for the microphone (iOS asks the user the first time), then answers `micPrepare`
/// with the headset's name.
#[allow(deprecated)]
pub(crate) fn prepare(_mtm: MainThreadMarker) {
    match mic_granted() {
        Some(true) => answer_prepare(true),
        Some(false) => answer_prepare(false),
        None => {
            let asked = RcBlock::new(|granted: Bool| {
                let granted = granted.as_bool();
                DispatchQueue::main().exec_async(move || answer_prepare(granted));
            });
            unsafe { AVAudioSession::sharedInstance().requestRecordPermission(&asked) };
        }
    }
}

fn answer_prepare(granted: bool) {
    if !granted {
        answer("micPrepare", Err(reason::MICROPHONE_REFUSED.into()));
        return;
    }
    match session_start() {
        Ok(()) => answer("micPrepare", Ok(headset_name())),
        Err(e) => answer("micPrepare", Err(e)),
    }
}

// --- The microphone ---------------------------------------------------------------------

/// The AAC-LC encoder of the voice, used on the capture's thread.
struct Encoder {
    converter: Retained<AVAudioConverter>,
    aac: Retained<AVAudioFormat>,
    max_packet: isize,
}

/// What receives each buffer of the microphone, for the voice commands.
pub(crate) type Listener = Box<dyn Fn(&AVAudioPCMBuffer)>;

/// What the microphone feeds, shared with the capture's thread.
#[derive(Default)]
struct Feed {
    voice: Option<Encoder>,
    /// The voice commands: each buffer of the microphone, as it comes.
    listener: Option<Listener>,
}

// SAFETY: the feed is only used under its mutex, by the main thread (to change it) and by
// the capture's thread (to use it), one at a time; the converter and the listener do not
// need a given thread.
unsafe impl Send for Feed {}

struct Capture {
    engine: Retained<AVAudioEngine>,
    input: Retained<AVAudioInputNode>,
}

thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

static FEED: Mutex<Option<Feed>> = Mutex::new(None);

fn with_feed<T>(f: impl FnOnce(&mut Feed) -> T) -> T {
    let mut feed = FEED.lock().unwrap_or_else(|e| e.into_inner());
    f(feed.get_or_insert_with(Feed::default))
}

/// The AAC-LC format of the voice on the air.
fn aac_format() -> Result<Retained<AVAudioFormat>, String> {
    let mut asbd = AudioStreamBasicDescription {
        mSampleRate: f64::from(air::SAMPLE_RATE),
        mFormatID: FORMAT_AAC,
        mFormatFlags: AAC_LC,
        mBytesPerPacket: 0,
        mFramesPerPacket: air::FRAME_SAMPLES,
        mBytesPerFrame: 0,
        mChannelsPerFrame: u32::from(air::CHANNELS),
        mBitsPerChannel: 0,
        mReserved: 0,
    };
    unsafe {
        AVAudioFormat::initWithStreamDescription(AVAudioFormat::alloc(), NonNull::from(&mut asbd))
    }
    .ok_or_else(|| "AAC format refused".into())
}

/// The PCM format of the playback: the rate and channels of the voice on the air.
fn pcm_format() -> Result<Retained<AVAudioFormat>, String> {
    unsafe {
        AVAudioFormat::initWithCommonFormat_sampleRate_channels_interleaved(
            AVAudioFormat::alloc(),
            AVAudioCommonFormat::PCMFormatFloat32,
            f64::from(air::SAMPLE_RATE),
            u32::from(air::CHANNELS),
            false,
        )
    }
    .ok_or_else(|| "PCM format refused".into())
}

/// Starts the microphone if it is not running.
fn capture_start() -> Result<(), String> {
    if CAPTURE.with(|c| c.borrow().is_some()) {
        return Ok(());
    }
    if mic_granted() != Some(true) {
        return Err(reason::MICROPHONE_REFUSED.into());
    }
    session_start()?;
    let engine = unsafe { AVAudioEngine::new() };
    let input = unsafe { engine.inputNode() };
    let format = unsafe { input.outputFormatForBus(0) };
    let tap = RcBlock::new(
        |buffer: NonNull<AVAudioPCMBuffer>, _when: NonNull<AVAudioTime>| {
            // SAFETY: iOS gives a valid buffer for the time of the call.
            let buffer = unsafe { buffer.as_ref() };
            with_feed(|feed| {
                if let Some(listen) = &feed.listener {
                    listen(buffer);
                }
                if let Some(encoder) = &feed.voice {
                    level(buffer);
                    encode(encoder, buffer);
                }
            });
        },
    );
    unsafe {
        input.installTapOnBus_bufferSize_format_block(
            0,
            air::FRAME_SAMPLES * 4,
            Some(&format),
            RcBlock::as_ptr(&tap),
        );
        engine.prepare();
        if let Err(e) = engine.startAndReturnError() {
            input.removeTapOnBus(0);
            return Err(format!("microphone: {}", e.localizedDescription()));
        }
    }
    CAPTURE.with(|c| *c.borrow_mut() = Some(Capture { engine, input }));
    Ok(())
}

/// Stops the microphone when nothing uses it.
fn capture_stop_if_idle() {
    let idle = with_feed(|f| f.voice.is_none() && f.listener.is_none());
    if !idle {
        return;
    }
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().take() {
            unsafe {
                c.engine.stop();
                c.input.removeTapOnBus(0);
            }
        }
    });
}

/// The level of a buffer of the microphone, to the app.
fn level(buffer: &AVAudioPCMBuffer) {
    let Some(e) = events() else { return };
    let n = unsafe { buffer.frameLength() } as usize;
    let channels = unsafe { buffer.floatChannelData() };
    if channels.is_null() || n == 0 {
        return;
    }
    // SAFETY: a float buffer has one pointer per channel, each to `frameLength` samples.
    let samples = unsafe { std::slice::from_raw_parts((*channels).as_ptr(), n) };
    e.samples(samples);
}

/// Encodes a buffer of the microphone: each AAC frame to the app.
fn encode(encoder: &Encoder, buffer: &AVAudioPCMBuffer) {
    let buffer = buffer.retain();
    let given = Cell::new(false);
    let feed = RcBlock::new(
        move |_n: AVAudioPacketCount,
              status: NonNull<AVAudioConverterInputStatus>|
              -> *mut AVAudioBuffer {
            // SAFETY: the converter gives a valid pointer for its status.
            if given.replace(true) {
                unsafe { status.write(AVAudioConverterInputStatus::NoDataNow) };
                null_mut()
            } else {
                unsafe { status.write(AVAudioConverterInputStatus::HaveData) };
                Retained::as_ptr(&buffer).cast_mut().cast()
            }
        },
    );
    loop {
        let out = unsafe {
            AVAudioCompressedBuffer::initWithFormat_packetCapacity_maximumPacketSize(
                AVAudioCompressedBuffer::alloc(),
                &encoder.aac,
                8,
                encoder.max_packet,
            )
        };
        let status = unsafe {
            encoder.converter.convertToBuffer_error_withInputFromBlock(
                &out,
                None,
                RcBlock::as_ptr(&feed),
            )
        };
        if let Some(e) = events() {
            for frame in unsafe { packets(&out) } {
                e.frame(&frame);
            }
        }
        if status != AVAudioConverterOutputStatus::HaveData {
            break;
        }
    }
}

/// The AAC frames of a converter's output.
unsafe fn packets(out: &AVAudioCompressedBuffer) -> Vec<Vec<u8>> {
    let count = unsafe { out.packetCount() } as usize;
    let descriptions = unsafe { out.packetDescriptions() };
    let length = unsafe { out.byteLength() } as usize;
    if descriptions.is_null() || count == 0 {
        return Vec::new();
    }
    // SAFETY: the buffer holds `count` descriptions and `length` bytes.
    let descriptions = unsafe { std::slice::from_raw_parts(descriptions, count) };
    let bytes = unsafe { std::slice::from_raw_parts(out.data().as_ptr().cast::<u8>(), length) };
    descriptions
        .iter()
        .filter_map(|d| {
            let at = usize::try_from(d.mStartOffset).ok()?;
            bytes
                .get(at..at + d.mDataByteSize as usize)
                .map(<[u8]>::to_vec)
        })
        .collect()
}

/// Opens the microphone for the voice; answers `micOpen`.
pub(crate) fn open_voice(_mtm: MainThreadMarker) {
    let result = (|| -> Result<(), String> {
        if with_feed(|f| f.voice.is_some()) {
            return Ok(());
        }
        // The microphone first: the encoder takes its format.
        capture_start()?;
        let pcm = CAPTURE
            .with(|c| {
                c.borrow()
                    .as_ref()
                    .map(|c| unsafe { c.input.outputFormatForBus(0) })
            })
            .ok_or("microphone not available")?;
        let encoder = (|| -> Result<Encoder, String> {
            let aac = aac_format()?;
            let converter = unsafe {
                AVAudioConverter::initFromFormat_toFormat(AVAudioConverter::alloc(), &pcm, &aac)
            }
            .ok_or("AAC encoder not available")?;
            unsafe { converter.setBitRate(air::BIT_RATE as isize) };
            let max_packet = unsafe { converter.maximumOutputPacketSize() }.max(1);
            Ok(Encoder {
                converter,
                aac,
                max_packet,
            })
        })();
        match encoder {
            Ok(encoder) => {
                with_feed(|f| f.voice = Some(encoder));
                Ok(())
            }
            Err(e) => {
                capture_stop_if_idle();
                Err(e)
            }
        }
    })();
    answer("micOpen", result.map(|()| String::new()));
}

pub(crate) fn close_voice(_mtm: MainThreadMarker) {
    with_feed(|f| f.voice = None);
    capture_stop_if_idle();
}

/// Gives each buffer of the microphone to `listen` until [`unlisten`].
pub(crate) fn listen(listen: Listener) -> Result<(), String> {
    with_feed(|f| f.listener = Some(listen));
    capture_start().inspect_err(|_| {
        with_feed(|f| f.listener = None);
    })
}

pub(crate) fn unlisten() {
    with_feed(|f| f.listener = None);
    capture_stop_if_idle();
}

// --- The playback -----------------------------------------------------------------------

struct Voice {
    converter: Retained<AVAudioConverter>,
    node: Retained<AVAudioPlayerNode>,
    queued: u32,
}

struct Player {
    engine: Retained<AVAudioEngine>,
    aac: Retained<AVAudioFormat>,
    pcm: Retained<AVAudioFormat>,
    voices: HashMap<String, Voice>,
}

thread_local! {
    static PLAYER: RefCell<Option<Player>> = const { RefCell::new(None) };
}

fn with_player<T>(f: impl FnOnce(&mut Player) -> Result<T, String>) -> Result<T, String> {
    PLAYER.with(|p| {
        let mut p = p.borrow_mut();
        if p.is_none() {
            *p = Some(Player {
                engine: unsafe { AVAudioEngine::new() },
                aac: aac_format()?,
                pcm: pcm_format()?,
                voices: HashMap::new(),
            });
        }
        let player = p.as_mut().expect("set above");
        if !unsafe { player.engine.isRunning() } {
            session_start()?;
            unsafe {
                // The engine needs a node on its mixer to start.
                let _ = player.engine.mainMixerNode();
                player.engine.prepare();
                player
                    .engine
                    .startAndReturnError()
                    .map_err(|e| format!("loudspeaker: {}", e.localizedDescription()))?;
            }
        }
        f(player)
    })
}

/// A player node on the engine's mixer, in the format of the voice on the air.
fn new_node(p: &Player) -> Retained<AVAudioPlayerNode> {
    let node = unsafe { AVAudioPlayerNode::new() };
    unsafe {
        p.engine.attachNode(&node);
        p.engine
            .connect_to_format(&node, &p.engine.mainMixerNode(), Some(&p.pcm));
    }
    node
}

fn new_voice(p: &Player, gain: f32) -> Result<Voice, String> {
    let converter = unsafe {
        AVAudioConverter::initFromFormat_toFormat(AVAudioConverter::alloc(), &p.aac, &p.pcm)
    }
    .ok_or("AAC decoder not available")?;
    // The AudioSpecificConfig of the voice on the air (WebCodecs `description`, Android
    // `csd-0`).
    let cookie = NSData::with_bytes(&air::audio_specific_config());
    unsafe { converter.setMagicCookie(Some(&cookie)) };
    let node = new_node(p);
    unsafe { node.setVolume(gain) };
    Ok(Voice {
        converter,
        node,
        queued: 0,
    })
}

/// One AAC frame decoded: the PCM buffers it gives (none while the decoder primes).
fn decode(
    voice: &Voice,
    aac: &AVAudioFormat,
    pcm: &AVAudioFormat,
    frame: &[u8],
) -> Vec<Retained<AVAudioPCMBuffer>> {
    let Ok(len) = u32::try_from(frame.len()) else {
        return Vec::new();
    };
    if len == 0 {
        return Vec::new();
    }
    let input = unsafe {
        AVAudioCompressedBuffer::initWithFormat_packetCapacity_maximumPacketSize(
            AVAudioCompressedBuffer::alloc(),
            aac,
            1,
            len as isize,
        )
    };
    unsafe {
        // SAFETY: the buffer holds `len` bytes and one packet description.
        std::ptr::copy_nonoverlapping(frame.as_ptr(), input.data().as_ptr().cast(), frame.len());
        input.setByteLength(len);
        input.setPacketCount(1);
        let description = input.packetDescriptions();
        if description.is_null() {
            return Vec::new();
        }
        description.write(AudioStreamPacketDescription {
            mStartOffset: 0,
            mVariableFramesInPacket: 0,
            mDataByteSize: len,
        });
    }
    let given = Cell::new(false);
    let feed = RcBlock::new(
        move |_n: AVAudioPacketCount,
              status: NonNull<AVAudioConverterInputStatus>|
              -> *mut AVAudioBuffer {
            // SAFETY: the converter gives a valid pointer for its status.
            if given.replace(true) {
                unsafe { status.write(AVAudioConverterInputStatus::NoDataNow) };
                null_mut()
            } else {
                unsafe { status.write(AVAudioConverterInputStatus::HaveData) };
                Retained::as_ptr(&input).cast_mut().cast()
            }
        },
    );
    let mut out = Vec::new();
    loop {
        let Some(buffer) = (unsafe {
            AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
                AVAudioPCMBuffer::alloc(),
                pcm,
                air::FRAME_SAMPLES * 2,
            )
        }) else {
            break;
        };
        let status = unsafe {
            voice.converter.convertToBuffer_error_withInputFromBlock(
                &buffer,
                None,
                RcBlock::as_ptr(&feed),
            )
        };
        if unsafe { buffer.frameLength() } > 0 {
            out.push(buffer);
        }
        if status != AVAudioConverterOutputStatus::HaveData {
            break;
        }
    }
    out
}

/// Detaches `node` from `engine` after `ms`, once what it holds has played.
fn detach_later(engine: Retained<AVAudioEngine>, node: Retained<AVAudioPlayerNode>, ms: u64) {
    struct Later(Retained<AVAudioEngine>, Retained<AVAudioPlayerNode>);
    // SAFETY: both go back to the main thread, where they were made.
    unsafe impl Send for Later {}
    unsafe impl Sync for Later {}
    impl Later {
        fn run(self) {
            unsafe {
                self.1.stop();
                self.0.detachNode(&self.1);
            }
        }
    }
    let later = Later(engine, node);
    let when = DispatchTime::NOW.time(i64::try_from(ms * 1_000_000).unwrap_or(i64::MAX));
    let _ = DispatchQueue::main().after(when, move || later.run());
}

/// A part of a voice message of another member (see `crate::play`).
pub(crate) fn play(
    _mtm: MainThreadMarker,
    burst: &str,
    phase: &str,
    frames: Vec<Vec<u8>>,
    gain: f32,
) {
    let _ = with_player(|p| {
        if let Some(v) = p.voices.get(burst) {
            unsafe { v.node.setVolume(gain) };
        }
        // A member muted for this rider (gain 0) is not decoded at all.
        if !p.voices.contains_key(burst)
            && gain > 0.0
            && phase != "canceled"
            && (phase == "started" || !frames.is_empty())
        {
            let voice = new_voice(p, gain)?;
            p.voices.insert(burst.to_string(), voice);
        }
        let (aac, pcm) = (p.aac.clone(), p.pcm.clone());
        if let Some(voice) = p.voices.get_mut(burst) {
            for frame in &frames {
                for buffer in decode(voice, &aac, &pcm, frame) {
                    unsafe {
                        voice
                            .node
                            .scheduleBuffer_completionHandler(&buffer, null_mut())
                    };
                    voice.queued += 1;
                }
            }
            if voice.queued >= JITTER_FRAMES && !unsafe { voice.node.isPlaying() } {
                unsafe { voice.node.play() };
            }
        }
        if phase == "ended" || phase == "canceled" {
            if let Some(v) = p.voices.remove(burst) {
                if phase == "ended" && v.queued > 0 && !unsafe { v.node.isPlaying() } {
                    unsafe { v.node.play() };
                }
                let ms = u64::from(v.queued) * u64::from(air::FRAME_SAMPLES) * 1000
                    / u64::from(air::SAMPLE_RATE);
                detach_later(p.engine.clone(), v.node, ms + 1000);
            }
        }
        Ok(())
    });
}

/// The samples of a short sound, at the rate of the voice on the air.
fn earcon_samples(tones: &[(f32, u16)]) -> Vec<f32> {
    let rate = air::SAMPLE_RATE as f32;
    let ramp = (rate / 100.0) as usize;
    let mut out = Vec::new();
    for &(hz, ms) in tones {
        let n = usize::from(ms) * air::SAMPLE_RATE as usize / 1000;
        for i in 0..n {
            let edge = (i.min(n - 1 - i) as f32 / ramp as f32).min(1.0);
            let s = if hz > 0.0 {
                EARCON_LEVEL * edge * (2.0 * std::f32::consts::PI * hz * i as f32 / rate).sin()
            } else {
                0.0
            };
            out.push(s);
        }
    }
    out
}

pub(crate) fn earcon(_mtm: MainThreadMarker, tones: &[(f32, u16)]) {
    let samples = earcon_samples(tones);
    let Ok(n) = u32::try_from(samples.len()) else {
        return;
    };
    if n == 0 {
        return;
    }
    let _ = with_player(|p| {
        let buffer = unsafe {
            AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &p.pcm, n)
        }
        .ok_or("no buffer")?;
        unsafe {
            buffer.setFrameLength(n);
            let channels = buffer.floatChannelData();
            if channels.is_null() {
                return Err("no buffer".into());
            }
            // SAFETY: the buffer holds `n` samples on its one channel.
            std::ptr::copy_nonoverlapping(samples.as_ptr(), (*channels).as_ptr(), samples.len());
        }
        let node = new_node(p);
        unsafe {
            node.scheduleBuffer_completionHandler(&buffer, null_mut());
            node.play();
        }
        detach_later(
            p.engine.clone(),
            node,
            u64::from(n) * 1000 / u64::from(air::SAMPLE_RATE) + 200,
        );
        Ok(())
    });
}
