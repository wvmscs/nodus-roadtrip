// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The sound of Roadtrip in the browser: the microphone encoded in AAC-LC 16 kHz mono,
// 64 ms frames (the format of B2's live voice, the one of the bitchat apps), the voice of
// the others decoded and played, the short sounds of the app, and the button of the
// headset. The system chooses the audio device: a Bluetooth headset when one is connected.
// Called by the app (src/device.rs); the decisions (when to send, what to play) are in
// roadtrip-core.
"use strict";
(function () {
    // The voice on the air, set by the app from roadtrip-core (voice::air), the same for
    // the Android app: configure() before any other call.
    let AAC = "";
    let ASC = new Uint8Array(0); // AudioSpecificConfig
    let RATE = 0;
    let BITRATE = 0;
    let CHANNELS = 0;
    let FRAME_US = 0;
    let FRAME_SAMPLES = 0;

    function configure(json) {
        const air = JSON.parse(json);
        AAC = air.webCodec;
        ASC = unb64(air.asc);
        RATE = air.sampleRate;
        BITRATE = air.bitRate;
        CHANNELS = air.channels;
        FRAME_SAMPLES = air.frameSamples;
        FRAME_US = (air.frameSamples * 1e6) / air.sampleRate;
    }

    let output = null; // AudioContext of what the rider hears
    let mic = null; // { stream, ctx, node, encoder }
    const voices = new Map(); // burst -> { decoder, at }
    // Counters for the measures of the voice delay: time (ms since 1970) of the first frame
    // encoded here and of the first frame of another member decoded here.
    const stats = { sent: 0, firstSentMs: 0, decoded: 0, firstDecodedMs: 0, bursts: 0 };
    let silent = null; // <audio> that keeps the media session of the headset button

    function ears() {
        if (!output) {
            output = new AudioContext();
        }
        if (output.state === "suspended") {
            output.resume();
        }
        return output;
    }

    function b64(bytes) {
        let s = "";
        for (let i = 0; i < bytes.length; i++) {
            s += String.fromCharCode(bytes[i]);
        }
        return btoa(s);
    }

    function unb64(text) {
        const s = atob(text);
        const out = new Uint8Array(s.length);
        for (let i = 0; i < s.length; i++) {
            out[i] = s.charCodeAt(i);
        }
        return out;
    }

    // Opens the microphone. onSamples(Float32Array) for each frame of samples (its
    // level), then onFrame(base64) for each AAC frame, in the same order.
    async function open(onSamples, onFrame) {
        if (mic) {
            return;
        }
        const stream = await navigator.mediaDevices.getUserMedia({
            audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
        });
        const ctx = new AudioContext({ sampleRate: RATE });
        await ctx.audioWorklet.addModule(new URL("./voice-worklet.js", document.baseURI).href);
        const node = new AudioWorkletNode(ctx, "roadtrip-frames", {
            processorOptions: { frameSamples: FRAME_SAMPLES },
        });
        const encoder = new AudioEncoder({
            output: (chunk) => {
                const data = new Uint8Array(chunk.byteLength);
                chunk.copyTo(data);
                stats.sent += 1;
                if (!stats.firstSentMs) {
                    stats.firstSentMs = Date.now();
                }
                onFrame(b64(data));
            },
            error: (e) => console.error("roadtrip voice encoder", e),
        });
        encoder.configure({ codec: AAC, sampleRate: RATE, numberOfChannels: CHANNELS, bitrate: BITRATE });
        let t = 0;
        node.port.onmessage = (e) => {
            const pcm = e.data;
            onSamples(pcm);
            const data = new AudioData({
                format: "f32",
                sampleRate: RATE,
                numberOfFrames: pcm.length,
                numberOfChannels: CHANNELS,
                timestamp: t,
                data: pcm,
            });
            t += (pcm.length * 1e6) / RATE;
            encoder.encode(data);
            data.close();
        };
        ctx.createMediaStreamSource(stream).connect(node);
        mic = { stream, ctx, node, encoder };
    }

    function close() {
        if (!mic) {
            return;
        }
        const m = mic;
        mic = null;
        m.stream.getTracks().forEach((t) => t.stop());
        m.node.port.onmessage = null;
        m.ctx.close();
        if (m.encoder.state === "configured") {
            m.encoder.flush().finally(() => m.encoder.close());
        }
    }

    // Asks the browser for the microphone once, at the start of the trip, so that the
    // question does not come while riding.
    async function prepare() {
        const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
        stream.getTracks().forEach((t) => t.stop());
        const devices = await navigator.mediaDevices.enumerateDevices();
        const input = devices.find((d) => d.kind === "audioinput" && d.deviceId === "default") ||
            devices.find((d) => d.kind === "audioinput");
        return input ? input.label : "";
    }

    // A voice message of another member: phase started, frames, ended or canceled. gain:
    // 0 to 1 (the group is lowered during a private exchange), followed while it plays.
    function play(burst, phase, frames, gain) {
        let v = voices.get(burst);
        if (v) {
            v.gain.gain.value = gain;
        }
        // A member muted for this rider (gain 0) is not decoded at all.
        if (!v && gain > 0 && phase !== "canceled" && (phase === "started" || (frames && frames.length))) {
            const ctx = ears();
            v = { at: 0, decoder: null, gain: ctx.createGain() };
            v.gain.gain.value = gain;
            v.gain.connect(ctx.destination);
            v.decoder = new AudioDecoder({
                output: (data) => {
                    const n = data.numberOfFrames;
                    const pcm = new Float32Array(n);
                    data.copyTo(pcm, { planeIndex: 0, format: "f32-planar" });
                    const buf = ctx.createBuffer(1, n, data.sampleRate);
                    buf.copyToChannel(pcm, 0);
                    data.close();
                    const src = ctx.createBufferSource();
                    src.buffer = buf;
                    src.connect(v.gain);
                    // A small margin absorbs the jitter of the network.
                    v.at = Math.max(v.at, ctx.currentTime + 0.12);
                    src.start(v.at);
                    v.at += buf.duration;
                    stats.decoded += 1;
                    if (!stats.firstDecodedMs) {
                        stats.firstDecodedMs = Date.now();
                    }
                },
                error: (e) => console.error("roadtrip voice decoder", e),
            });
            v.decoder.configure({ codec: AAC, sampleRate: RATE, numberOfChannels: CHANNELS, description: ASC });
            v.t = 0;
            voices.set(burst, v);
            stats.bursts += 1;
        }
        if (!v) {
            return;
        }
        for (const f of frames || []) {
            v.decoder.decode(new EncodedAudioChunk({ type: "key", timestamp: v.t, data: unb64(f) }));
            v.t += FRAME_US;
        }
        if (phase === "ended" || phase === "canceled") {
            voices.delete(burst);
            v.decoder.flush().finally(() => v.decoder.close());
        }
    }

    // A short sound: [[hz, ms], ...]; 0 Hz is a pause.
    function earcon(tones) {
        const ctx = ears();
        let at = ctx.currentTime + 0.02;
        for (const [hz, ms] of tones) {
            const d = ms / 1000;
            if (hz > 0) {
                const osc = ctx.createOscillator();
                const gain = ctx.createGain();
                osc.frequency.value = hz;
                gain.gain.setValueAtTime(0, at);
                gain.gain.linearRampToValueAtTime(0.25, at + 0.01);
                gain.gain.setValueAtTime(0.25, at + d - 0.02);
                gain.gain.linearRampToValueAtTime(0, at + d);
                osc.connect(gain).connect(ctx.destination);
                osc.start(at);
                osc.stop(at + d);
            }
            at += d;
        }
    }

    // A short WAV of silence, played in a loop: the browser then gives the play and
    // pause buttons of the headset to the page (Media Session).
    function silence() {
        const n = 8000;
        const buf = new ArrayBuffer(44 + n * 2);
        const v = new DataView(buf);
        const w = (o, s) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
        w(0, "RIFF");
        v.setUint32(4, 36 + n * 2, true);
        w(8, "WAVEfmt ");
        v.setUint32(16, 16, true);
        v.setUint16(20, 1, true);
        v.setUint16(22, 1, true);
        v.setUint32(24, 8000, true);
        v.setUint32(28, 16000, true);
        v.setUint16(32, 2, true);
        v.setUint16(34, 16, true);
        w(36, "data");
        v.setUint32(40, n * 2, true);
        return URL.createObjectURL(new Blob([buf], { type: "audio/wav" }));
    }

    // The buttons of the headset: play or pause call onPress (talk, or take a call); next
    // or previous track call onCommand (a voice command). A browser cannot see a long
    // press. To call from a click (the browser plays sound only after a gesture).
    function headset(onPress, onCommand) {
        ears();
        if (!("mediaSession" in navigator)) {
            return false;
        }
        if (!silent) {
            silent = new Audio(silence());
            silent.loop = true;
        }
        silent.play().catch(() => {});
        navigator.mediaSession.metadata = new MediaMetadata({ title: "NodusRetis Roadtrip" });
        for (const action of ["play", "pause", "stop", "nexttrack", "previoustrack"]) {
            const call = action.endsWith("track") ? onCommand : onPress;
            try {
                navigator.mediaSession.setActionHandler(action, () => {
                    call();
                    // Keeps the page the owner of the buttons.
                    silent.play().catch(() => {});
                });
            } catch (e) {
                // An action this browser does not know.
            }
        }
        return true;
    }

    window.roadtripVoice = {
        // The browser can encode the voice (WebCodecs AAC) and read the microphone.
        configure,
        supported: () => !!(window.AudioEncoder && window.AudioWorkletNode && navigator.mediaDevices),
        prepare,
        open,
        close,
        play,
        earcon: (json) => earcon(JSON.parse(json)),
        headset,
        stats: () => JSON.stringify(stats),
    };
})();
