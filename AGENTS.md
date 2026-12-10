# Guidelines for agents (and contributors)

This repository holds NodusRetis Roadtrip, an app on top of B2. The general rules of B2
apply: see `AGENTS.md` in [wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis). In
short:

1. **SPDX header on every new file**:
   <!-- REUSE-IgnoreStart -->
   `SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)` then
   `SPDX-License-Identifier: GPL-3.0-or-later`,
   <!-- REUSE-IgnoreEnd -->
   or an entry in `REUSE.toml`. `reuse lint` must pass.
2. **No warnings**: `cargo fmt` and `clippy -D warnings` clean. Rust 1.92 minimum.
3. **Repository language: English (UK)**, with `name.fr.md` next to a document when a
   French version is useful. Conversations with the owner may stay in French.
4. **The B2 core stays as small as possible.** All that is specific to Roadtrip stays here.
   B2 is used through its libraries, by a git dependency pinned to a commit of nodus-retis;
   never copy its code here. A need in B2 is a generic function, proposed in nodus-retis.
5. **Secrets only through the environment**: never in code, config, tests, logs or commits.
6. **Position and voice are personal data**: never in issues, commits or test data from a
   real person; test tracks are synthetic. The metrology log stays on the device unless its
   user exports it.
7. **The code follows the design approved by the owner** (`docs/design.md`); a change of
   design is approved before its code.
8. **CI never starts by itself.** Nothing is compiled on the owner's Mac
   without the owner's agreement.
9. One branch per topic, PR to `main`, merged by the owner only.
