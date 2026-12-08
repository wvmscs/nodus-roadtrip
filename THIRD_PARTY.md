# Third-party code

Code that this repository includes as it is published, with its own copyright and licence.
The licence texts are in [`LICENSES/`](LICENSES) and beside each file; `REUSE.toml` records
them.

| Files | Project | Version | Licence | Source |
| --- | --- | --- | --- | --- |
| `apps/roadtrip/public/maplibre-gl-csp.js`, `maplibre-gl-csp-worker.js`, `maplibre-gl.css` | MapLibre GL JS | 5.24.1 | BSD-3-Clause (with parts under MIT), `maplibre-gl.LICENSE.txt` | npm `maplibre-gl` (build for a strict Content-Security-Policy) |
| `apps/roadtrip/public/pmtiles.js` | PMTiles | 4.5.0 | BSD-3-Clause, `pmtiles.LICENSE.txt` | npm `pmtiles` |
| `apps/roadtrip/public/vosk.wasm.js`, `vosk.worker.js`, `vosk.wasm` | Vosk in the browser (Vosk and Kaldi in WebAssembly) | @lichess-org/vosk-browser 0.0.3 (fork of vosk-browser 0.0.8) | Apache-2.0, `LICENSES/Apache-2.0.txt` | npm `@lichess-org/vosk-browser`. `vosk.worker.js` is changed in two functions of Embind (`craftInvokerFunction`, `__emval_get_method_caller`): they no longer make code from text (as with Emscripten's `-sDYNAMIC_EXECUTION=0`), so that the worker runs under the Content-Security-Policy of `b2 web`, which forbids eval. The two other files are unchanged |

The speech models of Vosk are not in this repository either: `tools/vosk-models.py` downloads them (Apache-2.0, alphacephei.com/vosk/models) into the app before it is built.

The Android app also takes, at build time and without a copy here, Vosk for Android
(`com.alphacephei:vosk-android` 0.3.75) and JNA (`net.java.dev.jna:jna` 5.18.1), both
Apache-2.0, from Maven Central (`apps/roadtrip/Dioxus.toml`), and the B2 libraries of
nodus-retis (GPL-3.0-or-later), by a git dependency pinned to a commit.

The map data (region files) is not in this repository. The Protomaps basemap is made from
OpenStreetMap (ODbL); the map shows « © OpenStreetMap ».
