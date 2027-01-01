---
title: Check a published build by installing it into an empty home; the language switch key is on the Keyboard page
author: ZloyRadetski
date: 2027-01-01
branch: architecture
cost: { minutes: 61, tokens: 505193 }
id: l-8a3dbdfd
scope: repo
status: active
replaces: l-ee6f76c6
src: agent
touches:
  - session/parts.sh
  - crates/kvarts-update/src/source.rs
  - settings/60-keyboard.toml
  - crates/kvarts-settings/src/shortcuts.rs
  - crates/kvarts-keys/src/names.rs
  - crates/kvarts-wmd/src/portal.rs
  - CHANGELOG.md
  - CHANGELOG.ru.md
  - crates/kvarts-config/src/rice.rs
  - crates/kvarts-configd/src/main.rs
---

## Decided
A test compares what the installer reads with the list of what goes into a release, because 0.2.0 was published with a folder missing and every release install stopped halfway. To see a release install for real, unpack it and run its installer in a sandboxed empty home with the service manager stubbed.
The language switch key is a row on the Keyboard page, because people look for it next to the layouts. The row keeps the settings name the Shortcuts page already used for it, so that a choice made there is not lost. Recording takes two modifiers alone, because Alt+Shift could be stored but never pressed into the field.
The user asked for any number of layouts. Settings now keeps them as one ordered list, capped at four, because four is
all one keyboard map holds, for the desktop and for X11 programs alike. Going past four would mean swapping the loaded
set on the fly; that was not built and is the user's call (asked 2027-01-01).

In the code: `keyboard.layouts` in settings/60-keyboard.toml (`kind = "list"`, `source`, `max = 4`) runs
`kvarts-keyboard DELAY RATE LAYOUT...`. The old layout1/layout2 keys are joined in kvarts-config store.rs.
The Settings window draws such a list with the shared `ListCtl` in app.slint: a list whose items are picked from
`source`/`choices` gets a row, a typed list still has none.
When nothing is stored for a setting whose choices come from a source, only single-value settings fall back to one entry of the source. A list setting shows its whole default, because a list equal to its default is deliberately not written to the file.

## Tried and ruled out
Relying on installs from the repository to test a release: all folders are there, so they succeed whatever the list says.
Telling the user there was no setting at all: wrong, because the Shortcuts page builds rows for every bound system key and had it.
- Giving the keyboard map more than four layouts: checked with `xkbcli compile-keymap --layout us,ru,de,fr,es,it`,
  with and without `--input-format v2 --output-format v2`; the fifth and sixth are ignored with error XKB-595.
- Suspected the apply step first: it was right, only the settings window read the value wrong.
- A visual check of the list without pressing Save missed it; the fault only appears after saving a list equal to the default, or on a clean profile.

## Watch out
Running the download command again unpacks the published archive afresh, so a repair made inside the kept build is lost.
Before saying Kvarts has no setting for a key, look at the running Shortcuts page, because its system rows are built at run time and no manifest lists them.

In the code: `tree` in session/parts.sh, test in crates/kvarts-update/src/source.rs; `bwrap --ro-bind / /` with a writable scratch HOME and `env -i`. The row is in settings/60-keyboard.toml; `add_system_sections` and `record_modifiers` in crates/kvarts-settings/src/shortcuts.rs; `modifiers` in crates/kvarts-keys/src/names.rs.
- The layouts offered are a short hard-coded list (`layouts()` in kvarts-config source.rs), not all the system has.
- To picture the Settings window in the hidden session: spectacle is no longer installed here, so call KWin's
  `org.kde.KWin.ScreenShot2.CaptureWorkspace` from a small script, with `KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1`.
- The hidden session's config folder (`$XDG_RUNTIME_DIR/kvarts-dev-NAME-config`) outlives the run: remove it, or the
  next run starts with the last one's settings.
Check a new kind of setting on an empty profile and after Save, not only with a value already stored.

In the code: crates/kvarts-settings/src/main.rs, `unset_from_source`; test `an_unset_list_shows_all_of_its_default`.
