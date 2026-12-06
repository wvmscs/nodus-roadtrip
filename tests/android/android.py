# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Roadtrip on two Android phones (tests/android/run.sh).

    android.py <DevTools of rt-a> <DevTools of rt-b> <channel> <screenshots folder>

Each phone shows the Roadtrip page in its web view, served by the NodusRetis app's node.
The test joins both nodes to the channel (password RT_PASSWORD, through the page's API,
as the app's user would), then checks the page as on the web: the other member, the
phone's voice, the group voice. Prints `RA-xx PASSED/FAILED` lines; exits 1 if one failed.
"""

import os
import sys
import time

from playwright.sync_api import sync_playwright

CDP_A, CDP_B, CHANNEL, SHOTS = sys.argv[1:5]
PASSWORD = os.environ["RT_PASSWORD"]
failed = False


def verdict(rt, label, ok):
    global failed
    print(f"{rt} {'PASSED' if ok else 'FAILED'}  {label}", flush=True)
    failed |= not ok


def page_of(browser, name, errors):
    """The Roadtrip page in the phone's web view, once NodusRetis serves it."""
    for _ in range(60):
        for ctx in browser.contexts:
            for page in ctx.pages:
                if page.url.startswith("http://127.0.0.1"):
                    page.on("console", lambda m: m.type == "error" and errors.append(f"{name}: {m.text}"))
                    page.on("pageerror", lambda e: errors.append(f"{name}: {e}"))
                    return page
        time.sleep(1)
    return None


def aside_has(page, pattern, seconds):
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
    errors = []
    pages = {}
    for name, cdp in (("a", CDP_A), ("b", CDP_B)):
        browser = p.chromium.connect_over_cdp(cdp)
        page = page_of(browser, name, errors)
        if page is not None:
            try:
                page.wait_for_selector("select", timeout=60_000)
            except Exception:
                page = None
        pages[name] = page
    a, b = pages["a"], pages["b"]
    verdict(
        "RA-01",
        "on each phone, NodusRetis serves the Roadtrip page and logs it in (no code to type)",
        a is not None and b is not None,
    )
    if a is None or b is None:
        sys.exit(1)

    for page in (a, b):
        page.evaluate(
            """([channel, password]) => fetch('api/action', {method: 'POST',
                 headers: {'Content-Type': 'application/json'},
                 body: JSON.stringify({action: 'join', channel, password})})""",
            [CHANNEL, PASSWORD],
        )
        page.reload()
        page.wait_for_selector(f"select option[value='{CHANNEL}']", state="attached", timeout=60_000)
        page.select_option("select", CHANNEL)
        page.click("text=Utiliser ma position")
        page.wait_for_selector(".stopped", timeout=60_000)

    ok_a = aside_has(a, r"1,4 km", 180)
    ok_b = aside_has(b, r"1,4 km", 180)
    print(f"   rt-a sees: {a.inner_text('aside')!r}", flush=True)
    print(f"   rt-b sees: {b.inner_text('aside')!r}", flush=True)
    verdict("RA-02", "each phone shows the other member at 1.4 km (the phone's GPS)", ok_a and ok_b)
    a.screenshot(path=os.path.join(SHOTS, "1-rt-a.png"))
    b.screenshot(path=os.path.join(SHOTS, "1-rt-b.png"))

    a.click("text=Où sont les autres ?")
    try:
        a.wait_for_function("() => RoadtripAndroid.lastSpoken().includes('1,4 km')", timeout=15_000)
        ok = True
    except Exception:
        ok = False
    print(f"   rt-a's voice said: {a.evaluate('RoadtripAndroid.lastSpoken()')!r}", flush=True)
    verdict("RA-03", "« Où sont les autres ? » is read by the phone's voice (TextToSpeech)", ok)

    before = b.evaluate("JSON.parse(roadtripVoice.stats()).decoded")
    try:
        talk = a.locator("#talk")
        talk.wait_for(timeout=30_000)
        box = talk.bounding_box()
        a.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        a.mouse.down()
        a.wait_for_timeout(2_000)
        a.mouse.up()
        b.wait_for_function(
            "n => JSON.parse(roadtripVoice.stats()).decoded >= n + 5", arg=before, timeout=60_000
        )
        ok = True
    except Exception as e:
        print(f"   {e}", flush=True)
        ok = False
    print(f"   rt-a: {a.evaluate('roadtripVoice.stats()')}", flush=True)
    print(f"   rt-b: {b.evaluate('roadtripVoice.stats()')}", flush=True)
    verdict("RA-04", "rt-a talks to the group (the phone's AAC encoder): rt-b decodes its voice", ok)
    a.screenshot(path=os.path.join(SHOTS, "2-rt-a-parle.png"))

    real = [e for e in errors if "401" not in e]
    for e in real:
        print(f"   {e}", flush=True)
    verdict("RA-05", "no error on either page", not real)

sys.exit(1 if failed else 0)
