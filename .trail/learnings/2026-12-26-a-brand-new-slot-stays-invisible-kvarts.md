---
title: "A brand-new slot stays invisible in the hidden test session until its package and the slot list are put into the sandbox's own data folder"
author: Kvarts
date: 2026-12-26
branch: architecture
cost: { minutes: 26, tokens: 430010 }
id: l-b4729dac
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/grants.rs
  - crates/kvarts-config/src/manifest.rs
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-config/src/slots.rs
  - crates/kvarts-proto/src/lib.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-shelld/src/main.rs
  - crates/kvarts-wmd/src/keys.rs
  - crates/kvarts-wmd/src/main.rs
  - docs/ARCHITECTURE.md
---

## Decided
The hidden session reads the slot list and the packages from the installed copy, not from the tree, so a slot that was never installed draws nothing and the picture is just black. For the test, copy the new package and the slot list into the user's data folder from inside the sandbox: there that folder is a throwaway layer, and the real one is not touched.

The shortcut sheet asks for its list when it opens and shows what the system has really bound, not what the settings say, because another program may hold a key. The list needs its own permission, as it contains the user's commands.

## Tried and ruled out
- Pointing the data folder somewhere else by environment variable: the shell refuses packages outside the allowed folders, on purpose. Do not loosen that for a test.

## Watch out
- Copy only after checking that the folder really is the overlay, or the test writes into the real installation.
- The hidden session has no global shortcuts by default, so the list of keys may be empty there; the test copy of the script had that option removed.
- The hook variable takes the path of a script, not a command line.
- Keep transparency out of the raw picture, or an empty screen looks white.

In the code: scripts/kvarts-dev, scripts/kvarts-sandbox, `stat -f -c %T ~/.local/share` must say overlayfs; copy packages/<kind> to ~/.local/share/kvarts/builtin/ and slots.toml to ~/.local/share/kvarts/; option --no-global-shortcuts; KVARTS_DEV_HOOK; ffmpeg pixel format bgr0.
