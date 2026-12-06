// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The microphone in frames of 1024 samples (64 ms at 16 kHz), the size of an AAC frame of
// B2's live voice. Runs in the audio thread; public/voice.js encodes the frames.
"use strict";
class RoadtripFrames extends AudioWorkletProcessor {
    constructor() {
        super();
        this.frame = new Float32Array(1024);
        this.filled = 0;
    }

    process(inputs) {
        const input = inputs[0] && inputs[0][0];
        if (!input) {
            return true;
        }
        let i = 0;
        while (i < input.length) {
            const n = Math.min(input.length - i, this.frame.length - this.filled);
            this.frame.set(input.subarray(i, i + n), this.filled);
            this.filled += n;
            i += n;
            if (this.filled === this.frame.length) {
                this.port.postMessage(this.frame, [this.frame.buffer]);
                this.frame = new Float32Array(1024);
                this.filled = 0;
            }
        }
        return true;
    }
}
registerProcessor("roadtrip-frames", RoadtripFrames);
