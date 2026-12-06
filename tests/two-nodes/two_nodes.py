# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Roadtrip app on two pages, one per B2 node (tests/two-nodes/run.sh).

    two_nodes.py <page of rt-a> <page of rt-b> <channel> <screenshots folder>

The access codes of `b2 web` come from RT_CODE_A and RT_CODE_B (never printed). Each page
gets a synthetic position (two points 1.4 km apart in Florence), logs in, chooses the
channel and shares its position. Then rt-a talks to the group (push to talk) and rt-b
writes a text while rt-a rides; rt-a calls rt-b privately; rt-a asks « où sont les autres » by voice. Prints one `RT-xx PASSED/FAILED` line per check (RT-01,
RT-02, RT-04 to RT-12; RT-03 is checked by run.sh on the node), the voice delay,
and exits 1 if one failed.
"""

import json
import os
import sys

from playwright.sync_api import sync_playwright

from tone_aac import FRAMES

URL_A, URL_B, CHANNEL, SHOTS = sys.argv[1:5]
CODES = {"a": os.environ["RT_CODE_A"], "b": os.environ["RT_CODE_B"]}
# Synthetic positions, never a real person's.
WHERE = {
    "a": {"latitude": 43.7696, "longitude": 11.2558},
    "b": {"latitude": 43.7796, "longitude": 11.2658},
}
COMMAND_WAV = os.path.join(os.path.dirname(os.path.abspath(__file__)), "command-fr.wav")
failed = False
TEXT = "Pause au prochain col"

# Before the scripts of the page. Chromium on Linux has no AAC encoder: this one gives the
# frames of a synthetic tone, one for each frame of the microphone (a fake device), so that
# the rest (worklet, levels, B2, decoder of the other page) is the real one. The reading
# aloud is recorded: there is no voice in the test machine.
SHIM = """(() => {
  const FRAMES = %s;
  let n = 0;
  window.AudioEncoder = class {
    constructor(init) { this.output = init.output; this.state = 'unconfigured'; }
    configure() { this.state = 'configured'; }
    encode() {
      const s = atob(FRAMES[n++ %% FRAMES.length]);
      const b = new Uint8Array(s.length);
      for (let i = 0; i < s.length; i++) b[i] = s.charCodeAt(i);
      this.output({ byteLength: b.length, copyTo: (d) => d.set(b) });
    }
    flush() { return Promise.resolve(); }
    close() { this.state = 'closed'; }
  };
  window.__spoken = [];
  speechSynthesis.speak = (u) => window.__spoken.push(u.text);
})();""" % json.dumps(FRAMES)


def verdict(rt, label, ok):
    global failed
    print(f"{rt} {'PASSED' if ok else 'FAILED'}  {label}", flush=True)
    failed |= not ok


def open_page(browser, name, url, errors):
    ctx = browser.new_context(
        viewport={"width": 1200, "height": 800},
        locale="fr-FR",
        geolocation=WHERE[name],
        permissions=["geolocation", "microphone"],
    )
    ctx.add_init_script(SHIM)
    page = ctx.new_page()
    page.on("console", lambda m: m.type == "error" and errors.append(f"{name}: {m.text}"))
    page.on("pageerror", lambda e: errors.append(f"{name}: {e}"))
    page.goto(url)
    page.wait_for_selector("input[type=password]", timeout=30_000)
    page.fill("input[type=password]", CODES[name])
    page.click("text=Se connecter")
    page.wait_for_selector(f"select option[value='{CHANNEL}']", state="attached", timeout=30_000)
    page.select_option("select", CHANNEL)
    page.click("text=Utiliser ma position")
    page.wait_for_selector(".stopped", timeout=30_000)
    return page


def aside_has(page, pattern, seconds):
    """Waits until the group list matches the regular expression `pattern`."""
    try:
        page.wait_for_function(
            "p => new RegExp(p).test((document.querySelector('aside') || {}).innerText || '')",
            arg=pattern,
            timeout=seconds * 1000,
        )
        return True
    except Exception:
        return False


with sync_playwright() as p:
    browser = p.chromium.launch(
        args=[
            "--use-fake-device-for-media-stream",
            "--use-fake-ui-for-media-stream",
            # The microphone says « où sont les autres » again and again (synthetic voice).
            f"--use-file-for-fake-audio-capture={COMMAND_WAV}",
        ]
    )
    errors = []
    a = open_page(browser, "a", URL_A, errors)
    b = open_page(browser, "b", URL_B, errors)

    # The first data of a member answers with the position: no wait of 5 min. B2 shows
    # a nickname with the end of its key when needed: « rt-b#43eb ».
    ok_a = aside_has(a, "rt-b(#[0-9a-f]+)?, 1,4 km", 60)
    ok_b = aside_has(b, "rt-a(#[0-9a-f]+)?, 1,4 km", 60)
    print(f"   rt-a sees: {a.inner_text('aside')!r}", flush=True)
    print(f"   rt-b sees: {b.inner_text('aside')!r}", flush=True)
    verdict("RT-01", "each page shows the other member at 1.4 km", ok_a and ok_b)
    a.screenshot(path=os.path.join(SHOTS, "1-rt-a.png"))
    b.screenshot(path=os.path.join(SHOTS, "1-rt-b.png"))

    a.click("text=Masquer ma position")
    ok = aside_has(b, "position masquée", 60)
    verdict("RT-02", "rt-a hides its position: rt-b shows it hidden", ok)
    b.screenshot(path=os.path.join(SHOTS, "2-rt-b-masque.png"))

    def stats(page):
        return json.loads(page.evaluate("roadtripVoice.stats()"))

    # rt-a holds « talk » for 2 s: about 30 frames of 64 ms go to the group.
    talk = a.locator("#talk")
    talk.wait_for(timeout=30_000)
    box = talk.bounding_box()
    a.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    a.mouse.down()
    a.wait_for_timeout(2_000)
    a.screenshot(path=os.path.join(SHOTS, "3-rt-a-parle.png"))
    a.mouse.up()
    try:
        b.wait_for_function("JSON.parse(roadtripVoice.stats()).decoded >= 10", timeout=30_000)
        ok = True
    except Exception:
        ok = False
    sa, sb = stats(a), stats(b)
    print(f"   rt-a: {sa}", flush=True)
    print(f"   rt-b: {sb}", flush=True)
    verdict("RT-05", "rt-a talks to the group: rt-b decodes its voice", ok)
    delay = sb["firstDecodedMs"] - sa["firstSentMs"]
    print(f"   voice delay (first frame encoded on rt-a, decoded on rt-b): {delay} ms", flush=True)
    verdict("RT-06", "voice delay below 2 s (direct link, without Tor)", ok and 0 < delay < 2_000)

    # rt-a rides, with the texts read aloud; rt-b writes in the group.
    a.click("text=Lu à voix haute")
    a.click(".segmented >> text=En route")
    a.wait_for_selector(".riding", timeout=10_000)
    b.evaluate(
        """([channel, text]) => fetch('api/send', {method: 'POST',
             headers: {'Content-Type': 'application/json'},
             body: JSON.stringify({conversation: {type: 'channel', id: channel}, text})})
             .then(r => r.status)""",
        [CHANNEL, TEXT],
    )
    try:
        a.wait_for_function(
            "t => window.__spoken.some(s => s.includes(t))", arg=TEXT, timeout=30_000
        )
        ok = True
    except Exception:
        ok = False
    print(f"   rt-a read aloud: {a.evaluate('window.__spoken')}", flush=True)
    print(f"   rt-a riding screen: {a.inner_text('.riding')!r}", flush=True)
    verdict("RT-07", "a text while riding is read aloud on rt-a", ok)
    a.screenshot(path=os.path.join(SHOTS, "4-rt-a-en-route.png"))

    # Passenger: the stopped screen shows the text, kept for the stop.
    a.click("text=Passager")
    try:
        a.wait_for_selector(f".messages >> text={TEXT}", timeout=10_000)
        ok = True
    except Exception:
        ok = False
    verdict("RT-08", "the text waits in the messages of the stopped screen", ok)
    a.screenshot(path=os.path.join(SHOTS, "5-rt-a-messages.png"))

    # The private exchange: rt-a calls rt-b, rt-b answers, rt-a talks to rt-b only, then
    # goes back to the group.
    a.click("button:has-text('Appeler rt-b')")
    try:
        b.wait_for_selector("#answer", timeout=30_000)
        b.wait_for_function(
            "() => window.__spoken.some(s => s.startsWith('rt-a appelle'))", timeout=5_000
        )
        ok = True
    except Exception:
        ok = False
    print(f"   rt-b hears: {b.evaluate('window.__spoken')}", flush=True)
    verdict("RT-09", "rt-a calls rt-b privately: rt-b hears « rt-a appelle »", ok)
    b.screenshot(path=os.path.join(SHOTS, "6-rt-b-appel.png"))

    before = stats(b)["decoded"]
    b.click("#answer")
    try:
        a.wait_for_selector("#back", timeout=30_000)
        talk = a.locator("#talk")
        talk.wait_for(timeout=10_000)
        box = talk.bounding_box()
        a.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        a.mouse.down()
        a.wait_for_timeout(2_000)
        a.mouse.up()
        b.wait_for_function(
            "n => JSON.parse(roadtripVoice.stats()).decoded >= n + 5", arg=before, timeout=30_000
        )
        ok = True
    except Exception:
        ok = False
    print(f"   rt-a: {a.inner_text('.call') if a.locator('.call').count() else ''!r}", flush=True)
    print(f"   rt-b: {stats(b)}", flush=True)
    verdict("RT-10", "rt-b answers: rt-a talks to rt-b only, rt-b decodes the private voice", ok)
    a.screenshot(path=os.path.join(SHOTS, "7-rt-a-prive.png"))

    a.click("#back")
    try:
        b.wait_for_function(
            "() => window.__spoken.some(s => s === 'Retour au groupe')", timeout=30_000
        )
        b.wait_for_selector("button:has-text('Appeler rt-a')", timeout=10_000)
        ok = True
    except Exception:
        ok = False
    verdict("RT-11", "rt-a goes back to the group: rt-b too, with « Retour au groupe »", ok)

    # rt-a says « où sont les autres » (the fake microphone): the app recognises it on the
    # device (Vosk) and speaks where rt-b is. The model comes from the node the first time.
    ok = False
    try:
        a.wait_for_selector("#command", timeout=180_000)
        for _ in range(3):
            said = a.evaluate("window.__spoken.length")
            a.click("#command")
            a.wait_for_function(
                "n => window.__spoken.length > n", arg=said, timeout=15_000
            )
            # Said without the end of the key: « rt-b, 1,4 km », not « rt-b#8f4b ».
            if any(s.startswith("rt-b,") for s in a.evaluate("window.__spoken")[said:]):
                ok = True
                break
            a.wait_for_selector("#command:not(.on)", timeout=10_000)
    except Exception as e:
        print(f"   {e}", flush=True)
    print(f"   rt-a commands: {a.evaluate('roadtripCommands.stats()')}", flush=True)
    print(f"   rt-a spoke: {a.evaluate('window.__spoken.slice(-2)')}", flush=True)
    verdict("RT-12", "rt-a says « où sont les autres »: the app speaks where rt-b is", ok)
    a.screenshot(path=os.path.join(SHOTS, "8-rt-a-commande.png"))

    # The page asks the node who the user is before the login: one 401 is expected.
    real = [e for e in errors if "401" not in e]
    for e in real:
        print(f"   {e}", flush=True)
    verdict("RT-04", "no error on either page", not real)
    browser.close()

sys.exit(1 if failed else 0)
