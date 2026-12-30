---
title: "The equalizer is its own app, and its simple mode is a six point graph"
author: ZloyRadetski
date: 2026-12-28
branch: architecture
cost: { minutes: 66, tokens: 699611 }
id: l-c19dbe85
scope: repo
status: active
src: agent
touches:
  - settings/62-sound.toml
  - docs/facet/look.md
  - docs/facet/README.md
  - docs/facet/liquid-glass.md
  - docs/facet/tone.md
  - docs/facet/behavior.md
  - docs/facet/components.md
  - docs/facet/layout.md
  - packages/file-pickers/kvarts/ColumnsView.qml
  - packages/file-pickers/kvarts/FileScroll.qml
---

## Decided
The system-wide equalizer is a separate app, not a Settings page (the user chose this). It is used while music plays rather than set once, and Settings pages are data manifests, so a graph there would be a one-off. Ways in: the existing taskbar volume menu (add to it, no second popup), one row on the Sound page, and the launcher. The sound is processed apart from the window, so closing the app changes nothing.
The simple mode is a graph of six points at fixed frequencies joined by straight lines with a gradient under them, dragged up and down only. The professional mode edits the same sound.
- The number field that can be typed into now uses the text field part, so it was moved below that part in the shared kit file. The move is not a tidy-up: putting it back breaks the build.
- A picture drawn inside a tile takes its height from the tile's sample height, not from its parent.
In the code: `Stepper` and `TextCtl` in crates/kvarts-ui/ui/kit.slint; `Tile` `sample-height`, used by `SimplePage` in crates/kvarts-equalizer/ui/app.slint.
- The screen recorder's system sound may now reconnect when no device was chosen by name. It follows the output device and survives the equalizer's filter restarting. A device picked by name is still never swapped.
In the code: `audio_input` in crates/kvarts-record-engine/src/pipeline.rs, stream property `node.dont-reconnect=false`.

## Tried and ruled out
Three named tone sliders as the simple mode: the user meant a graph like the one in music streaming apps.
- `height: parent.height - ...` for the preset curves: `parent` is the element written around it (the whole tile), not the clipped box the tile puts its children into, so low parts of the curve ran under the name and vanished. The build and tests pass with it.
- Leaving the capture as it was: with the filter appearing during a recording it was linked to both the headphones and the filter (sound twice), and with the filter stopping it died with "target not found".

## Watch out
No code yet, only mockups. A curve editor, a level meter and a number field are missing shared parts and need the user's agreement before they are built.

In the code: settings/62-sound.toml, packages/panel-parts/volume. Six points: 60, 150, 400 Hz, 1, 2.4, 15 kHz. PipeWire filter-chain is the proposed engine, not built.
- A part used above its declaration fails with "Unknown element", which reads like a missing import.
- Only a screenshot shows the clipped curve.
- With the equalizer running, captures of the system sound get the sound before the equalizer. That suits recordings.
- The window's own recorder taps the filter's output, and with no such node it ends at once instead of falling back to the microphone (checked on the host).
- `systemctl --user stop kvarts-equalizer` does not keep it stopped while the window is open: the window starts it again.
