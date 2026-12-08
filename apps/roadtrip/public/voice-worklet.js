// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The microphone in frames of the size of an AAC frame of B2's live voice (1024 samples,
// given by public/voice.js from roadtrip-core). Runs in the audio thread; voice.js encodes
// the frames.
"use strict";
class RoadtripFrames extends AudioWorkletProcessor {
    constructor(options) {
        super();
        this.size = options.processorOptions.frameSamples;
        this.frame = new Float32Array(this.size);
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
                this.frame = new Float32Array(this.size);
                this.filled = 0;
            }
        }
        return true;
    }
}
registerProcessor("roadtrip-frames", RoadtripFrames);
