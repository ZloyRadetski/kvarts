---
title: "Check a published build by installing it into an empty home, because installing from the repository cannot show a missing folder"
author: ZloyRadetski
date: 2027-01-01
branch: architecture
cost: { minutes: 6, tokens: 74877 }
id: l-ee6f76c6
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-update/src/source.rs
  - session/parts.sh
  - settings/60-keyboard.toml
  - settings/75-shortcuts.toml
---

## Decided
A test now compares what the installer reads with the list of what goes into a release. To see a release install for real, unpack it and run its installer in a sandboxed empty home with the service manager stubbed. Why: 0.2.0 was published with a folder missing, and every release install and update stopped halfway.
Nothing changed yet. Asked how to set the key: change it in Plasma's settings, because Kvarts reads the same KWin global shortcuts and so the choice carries over. A choice of key on the keyboard page was offered to the user.

## Tried and ruled out
Relying on installs from the repository: all folders are there, so they succeed whatever the list says.

## Watch out
Running the download command again unpacks the published archive afresh, so a repair made inside the kept build is lost.

In the code: `tree` in session/parts.sh, test in crates/kvarts-update/src/source.rs; `bwrap --ro-bind / /` with a writable scratch HOME and `env -i`.
The keyboard page's subtitle names Alt+Shift, which is wrong for many people because it is fixed text: without an earlier choice in Plasma the key is Meta+Alt+K.

In the code: the key is the `Switch to Next Keyboard Layout` action of `[KDE Keyboard Layout Switcher]` in kglobalshortcutsrc; settings/60-keyboard.toml and scripts/kvarts-keyboard do not write it; the shortcuts page (settings/75-shortcuts.toml) has no entry for it; scripts/kvarts-greeter turns it into an xkb `grp:` option for the login screen.
