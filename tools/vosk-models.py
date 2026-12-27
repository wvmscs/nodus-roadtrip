#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Puts the speech models of the voice commands into the app, before it is built.

    tools/vosk-models.py [<cache folder>] [--android <assets folder>]

Downloads the small Vosk models (French and English, about 40 MB each, Apache-2.0) from
alphacephei.com once into the cache folder (default: target/vosk-models), and writes them
as the app reads them: apps/roadtrip/public/models/vosk-fr.tar.gz and vosk-en.tar.gz (one
folder per archive). The models are not in the repository (.gitignore). The browser
keeps a model after its first use: the app reads it from the node once.

With --android, the models are also written for the Android app, as Vosk for Android
reads them from the APK's assets: <assets folder>/vosk-fr/ and vosk-en/, the model's files
with a file `uuid` (the SHA-256 of the zip), by which the app unpacks a model again only
when it changed.
"""

import hashlib
import io
import pathlib
import sys
import tarfile
import urllib.request
import zipfile

# Each model: its name at the source (URL below), and the SHA-256 of its zip, checked
# after each download and before each use.
MODELS = {
    "fr": ("vosk-model-small-fr-0.22", "cabf6180e177eb9b3a9a9d43a437bd5e549f3a7d09525e5d69a3fed787be12ad"),
    "en": ("vosk-model-small-en-us-0.15", "30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498"),
}
URL = "https://alphacephei.com/vosk/models/{}.zip"

root = pathlib.Path(__file__).resolve().parent.parent
args = sys.argv[1:]
android = None
if "--android" in args:
    i = args.index("--android")
    android = pathlib.Path(args[i + 1])
    del args[i : i + 2]
cache = pathlib.Path(args[0]) if args else root / "target" / "vosk-models"
out = root / "apps" / "roadtrip" / "public" / "models"
cache.mkdir(parents=True, exist_ok=True)
out.mkdir(parents=True, exist_ok=True)

for lang, (name, expected) in MODELS.items():
    archive = out / f"vosk-{lang}.tar.gz"
    zipped = cache / f"{name}.zip"
    if not zipped.exists():
        print(f"downloading {name}", flush=True)
        part = zipped.with_suffix(".part")
        with urllib.request.urlopen(URL.format(name)) as r, open(part, "wb") as f:
            while chunk := r.read(1 << 20):
                f.write(chunk)
        part.rename(zipped)
    digest = hashlib.sha256(zipped.read_bytes()).hexdigest()
    if digest != expected:
        zipped.unlink()
        sys.exit(f"{name}.zip: sha256 {digest}, expected {expected}: removed, run again")
    if android is not None:
        folder = android / f"vosk-{lang}"
        if folder.exists():
            for f in sorted(folder.rglob("*"), reverse=True):
                f.unlink() if not f.is_dir() else f.rmdir()
        folder.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(zipped) as z:
            for info in z.infolist():
                # The zip has one top folder, the model's name: its content goes in folder.
                rel = pathlib.PurePosixPath(info.filename).parts[1:]
                if info.is_dir() or not rel:
                    continue
                target = folder.joinpath(*rel)
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(z.read(info))
        (folder / "uuid").write_text(digest + "\n")
        print(f"{folder}: {name}, uuid {digest[:12]}")
    if archive.exists() and archive.stat().st_mtime >= zipped.stat().st_mtime:
        print(f"{archive.name}: up to date ({name}, sha256 {digest})")
        continue
    with zipfile.ZipFile(zipped) as z, tarfile.open(archive, "w:gz") as t:
        for info in z.infolist():
            if info.is_dir():
                continue
            data = z.read(info)
            entry = tarfile.TarInfo(info.filename)
            entry.size = len(data)
            entry.mode = 0o644
            t.addfile(entry, io.BytesIO(data))
    print(f"{archive.name}: {archive.stat().st_size} B ({name}, sha256 {digest})")
