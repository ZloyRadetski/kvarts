---
title: "Widget settings are per placed widget, saved in presets, and described by their own options file"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 15, tokens: 184178 }
id: l-ac7e914f
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-taskmgr/src/actions.rs
  - crates/kvarts-taskmgr/src/group.rs
  - crates/kvarts-taskmgr/src/main.rs
  - crates/kvarts-taskmgr/src/procs.rs
  - packages/widgets/clock/Main.qml
  - packages/widgets/clock/options.toml
  - shell/kvarts/modules/Presets.qml
  - shell/kvarts/modules/WidgetDrawer.qml
  - shell/kvarts/modules/WidgetOptions.qml
  - shell/kvarts/modules/WidgetStore.qml
---

## Decided
- Each copy of a desktop widget has its own settings. They are kept with the widget (not in the global config), and presets copy them; what a widget remembers (notes, lists) is still left out of presets.
- The widget declares them in a small data file, so a new option needs no UI code.
- The settings window is a small popover by the widget in the desktop editor, not a Settings page.
In the code: packages/widgets/<id>/options.toml ([[field]] with plain keys; kinds toggle, choice, text, number, slider, color); read by WidgetOptions in crates/kvarts-config/src/schema.rs and published as widgets.<id>.options (slots.rs). Values live under `__options` in ~/.local/share/kvarts/widget-data/<uid>.json; the widget gets a `cfg` property; presets carry them under the pseudo key `widget.options` ({uid: options}).
- The spectrum of everything the system plays comes from a small helper that listens to the monitor of the default output and is started by the shell only while a widget shows it; widgets never run processes themselves.
In the code: crates/kvarts-spectrum (pw-record with -P stream.capture.sink=true, FFT, 64 log bands, JSON line ~50/s), shell/qml/Kvarts/Spectrum.qml (watch/unwatch), permission audio.listen.

## Tried and ruled out
- Naming the file settings.toml: package settings.toml files are already page extensions for panels and parts, and the generic manifest checks scan every settings.toml, so a widget one would be misread.
- Reading pw-record output to stdout without -a: it writes an AU container (".snd" header, big-endian samples), so the little-endian reader saw full-scale flat noise (rms 0.57, same level at every frequency) even for quiet music.

## Watch out
- Not yet seen running on the desktop, only unit-tested; new strings have no translations.
- After changing the helper, run session/install.sh before testing: the shell starts the copy in ~/.local/bin, not target/.
- A standalone check without the desktop: QT_QPA_PLATFORM=offscreen QML_IMPORT_PATH=shell/qml quickshell -p <test shell.qml>, loading a widget's Main.qml in a Loader and grabbing an image.
- The QML engine lacks Object.fromEntries (and possibly Object.entries, structuredClone): a call fails with a TypeError and the handler silently does nothing, so buttons look dead. Build plain objects by hand.
In the code: after any QML change, run session/install.sh, wait a few seconds and check `journalctl --user --since "-30sec" | grep -iE "TypeError|ReferenceError"`. Found this way in the widget options popover (shell/kvarts/modules/Widgets.qml).
