# Test between two B2 nodes

The Roadtrip app between two real B2 nodes, as its users run it. Each node serves the app
with `b2 web --page`; a browser (Playwright, Chromium) opens one page per node.

```sh
B2=<path of the b2 binary> tests/two-nodes/run.sh [<screenshots folder>]
```

`b2` is built from [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis)
(`cargo build --release -p b2-cli`). The script builds the app for the web
(`dx bundle --release`, dioxus-cli at the version of the lock file), starts two nodes
(rt-a and rt-b) linked by the direct transport on the loopback, and makes both join a
channel with a password. No radio, no device, no network outside the machine.

## Checks

| Check | What |
| --- | --- |
| RT-01 | Each page shows the other member, at the right distance (two synthetic points 1.4 km apart) |
| RT-02 | « Hide my position » on rt-a: rt-b shows its position hidden |
| RT-03 | The data went through B2: rt-b's node received app data of `org.nodusretis.roadtrip` |
| RT-04 | No error on either page |
| RT-05 | rt-a holds « talk » for 2 s: rt-b decodes its voice (B2's live voice in the group) |
| RT-06 | The voice delay, first frame encoded on rt-a to first frame decoded on rt-b (direct link, without Tor), below 2 s; the value is printed |
| RT-07 | rt-a rides with « read aloud »: a text written by rt-b is read on rt-a |
| RT-08 | The text waits in the messages of rt-a's stopped screen |
| RT-09 | rt-a calls rt-b privately: rt-b hears « rt-a appelle » |
| RT-10 | rt-b answers: rt-a talks to rt-b only, and rt-b decodes the private voice (B2's live voice to one member, end-to-end encrypted) |
| RT-11 | rt-a goes back to the group: rt-b too, with « Retour au groupe » |
| RT-12 | rt-a says « où sont les autres »: the app recognises the command on the device and speaks where rt-b is; the time to load the speech model is printed |
| RT-13 | With `ROADTRIP_NODE` only: rt-a's program starts again on its folder, as after an update of the app: same identity, still in the group |

The browser's microphone is a fake device. Chromium on Linux has no AAC encoder: the page
gets the AAC frames of a synthetic 440 Hz tone (`tone_aac.py`) instead, one for each frame
of the microphone. The rest is the real one: the worklet, the levels, `b2 web`, the two
nodes and the decoder of rt-b. The reading aloud is recorded, as the machine has no voice.

The fake microphone plays `command-fr.wav` in a loop: « où sont les autres », said by a
synthetic voice (espeak-ng), at 16 kHz. The voice commands need the speech models: the
script puts them into the app with `tools/vosk-models.py`, which downloads them once from
alphacephei.com.

## Data kept

`target/two-nodes/`: the screenshots, the speech models as downloaded (`vosk-models/`,
about 80 MB) and, without `PLAYWRIGHT_PYTHON`, a Playwright
environment (about 400 MB with Chromium in `~/.cache/ms-playwright`). The app's build
stays in `apps/roadtrip/target`. The nodes, their logs and the access codes are in a
temporary folder removed at the end; nothing stays running. About 3 minutes once the app
is built.

## On the project's runner

The workflow `Two nodes` (`.github/workflows/two-nodes.yml`), started by hand, runs this
test on the self-hosted runner with the label `roadtrip`. The runner gives the `b2` to test
in its environment (`B2` in the runner's `.env` file); nothing of B2 is built. The
screenshots are an artifact of the run.
