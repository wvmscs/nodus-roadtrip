// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The voice commands: speech recognition on the device, with Vosk in WebAssembly (no
// audio leaves the device). The model of the language comes from the page's folder
// (models/vosk-<lang>.tar.gz, put there by tools/vosk-models.py) the first time; the
// browser then keeps it. The recognition is restricted to the sentences of the commands
// (the grammar, made by roadtrip-core). Called by the app (src/device.rs).
import { createVoskClient } from "./vosk.wasm.js";

const RATE = 16000;
const here = (path) => new URL(path, document.baseURI).href;
let client = null;
let clientLang = null;
let loading = null;
const stats = { loadMs: 0, heard: [] };

// Loads the model of `lang` (once; about 40 MB the first time, then from the browser).
function prepare(lang) {
    if (client && clientLang === lang) {
        return Promise.resolve(true);
    }
    if (loading) {
        return loading;
    }
    const t = Date.now();
    const modelUrl = here(`./models/vosk-${lang}.tar.gz`);
    // The Vosk client never answers when the model is missing: check it first (headers
    // only; the download is cancelled at once).
    loading = fetch(modelUrl)
        .then((r) => {
            if (r.body) {
                r.body.cancel();
            }
            if (!r.ok) {
                throw `HTTP ${r.status}`;
            }
            return createVoskClient({
                modelUrl,
                workerUrl: here("./vosk.worker.js"),
                wasmUrl: here("./vosk.wasm"),
                // Warnings and errors only: Kaldi's informations are not for the console.
                logLevel: -1,
            });
        })
        .then(
        (c) => {
            if (client) {
                client.terminate();
            }
            client = c;
            clientLang = lang;
            loading = null;
            stats.loadMs = Date.now() - t;
            return true;
        },
        (e) => {
            loading = null;
            throw new Error(`speech model ${lang}: ${e || "not found"}`);
        },
    );
    return loading;
}

// Listens for one command, at most `maxMs`: the transcript ("" if nothing was understood).
async function listen(lang, grammar, maxMs) {
    await prepare(lang);
    const stream = await navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
    });
    const ctx = new AudioContext({ sampleRate: RATE });
    await ctx.audioWorklet.addModule(here("./voice-worklet.js"));
    // The recognizer takes any chunk size: frames of 1024 samples (64 ms).
    const node = new AudioWorkletNode(ctx, "roadtrip-frames", {
        processorOptions: { frameSamples: 1024 },
    });
    const rec = new client.KaldiRecognizer(RATE, grammar);
    return new Promise((resolve) => {
        let done = false;
        let timer = null;
        const finish = (text) => {
            if (done) {
                return;
            }
            done = true;
            clearTimeout(timer);
            node.port.onmessage = null;
            stream.getTracks().forEach((t) => t.stop());
            ctx.close();
            rec.remove();
            const heard = (text || "").replaceAll("[unk]", "").trim();
            stats.heard.push(heard);
            resolve(heard);
        };
        rec.on("result", (m) => {
            const text = m && m.result && m.result.text;
            if (text) {
                finish(text);
            }
        });
        node.port.onmessage = (e) => rec.acceptWaveformFloat(e.data, RATE);
        ctx.createMediaStreamSource(stream).connect(node);
        timer = setTimeout(() => {
            rec.retrieveFinalResult();
            timer = setTimeout(() => finish(""), 800);
        }, maxMs);
    });
}

window.roadtripCommands = {
    supported: () => typeof WebAssembly === "object" && !!window.AudioWorkletNode && !!navigator.mediaDevices,
    prepare,
    listen: (lang, grammarJson, maxMs) => listen(lang, grammarJson, maxMs),
    stats: () => JSON.stringify(stats),
};
