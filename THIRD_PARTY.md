# Third-party code

Code that this repository includes as it is published, with its own copyright and licence.
The licence texts are in [`LICENSES/`](LICENSES) and beside each file; `REUSE.toml` records
them.

| Files | Project | Version | Licence | Source |
| --- | --- | --- | --- | --- |
| `apps/roadtrip/public/maplibre-gl-csp.js`, `maplibre-gl-csp-worker.js`, `maplibre-gl.css` | MapLibre GL JS | 5.24.1 | BSD-3-Clause (with parts under MIT), `maplibre-gl.LICENSE.txt` | npm `maplibre-gl` (build for a strict Content-Security-Policy) |
| `apps/roadtrip/public/pmtiles.js` | PMTiles | 4.5.0 | BSD-3-Clause, `pmtiles.LICENSE.txt` | npm `pmtiles` |
| `apps/roadtrip/public/vosk.wasm.js`, `vosk.worker.js`, `vosk.wasm` | Vosk in the browser (Vosk and Kaldi in WebAssembly) | @lichess-org/vosk-browser 0.0.3 (fork of vosk-browser 0.0.8) | Apache-2.0, `LICENSES/Apache-2.0.txt` | npm `@lichess-org/vosk-browser`. `vosk.worker.js` is changed in two functions of Embind (`craftInvokerFunction`, `__emval_get_method_caller`): they no longer make code from text (as with Emscripten's `-sDYNAMIC_EXECUTION=0`), so that the worker runs under the Content-Security-Policy of `b2 web`, which forbids eval. The two other files are unchanged |
| `apps/roadtrip-android/gradlew`, `gradlew.bat`, `gradle/wrapper/` | Gradle wrapper | 9.1.0 | Apache-2.0, `LICENSES/Apache-2.0.txt` | the Android project of dioxus-cli 0.7.10, unchanged |

The speech models of Vosk are not in this repository either: `tools/vosk-models.py` downloads them (Apache-2.0, alphacephei.com/vosk/models) into the app before it is built.

The map data (region files) is not in this repository. The Protomaps basemap is made from
OpenStreetMap (ODbL); the map shows « © OpenStreetMap ».
