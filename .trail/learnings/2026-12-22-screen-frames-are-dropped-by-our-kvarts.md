---
title: "Screen frames are dropped by our own probe, and the recording file is finished before the pipeline is torn down"
author: Kvarts
date: 2026-12-22
branch: architecture
cost: { minutes: 35, tokens: 309791 }
id: l-7c101318
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-record-engine/src/pipeline.rs
  - crates/kvarts-recordd/src/daemon.rs
  - packages/panel-parts/brightness/Popup.qml
  - packages/recorder/kvarts/Main.qml
  - packages/recorder/kvarts/i18n/ru.po
  - shell/qml/Kvarts/Controls/LevelRow.qml
  - shell/qml/Kvarts/Controls/SettingLevel.qml
  - shell/qml/Kvarts/Controls/qmldir
  - crates/kvarts-record-engine/src/main.rs
  - docs/PERF.md
---

## Decided
- Surplus screen pictures are dropped by a pad probe right after the screen source, and the encoder is told the frame rate through the caps event at the size filter.
- The recording file is finished first; stopping the pipeline comes after and is limited to 2 seconds, then the process leaves with `_exit`.
- The grace time after a game closes starts only if a game was really open. Otherwise changing the mode from "always" to "in games" kept recording the desktop and the microphone for 30 s.
- A missing MP4 muxer is reported when the engine starts, not at the first save.

In the code: `limit_rate`, `fix_size`, `within`/`TEARDOWN` in `crates/kvarts-record-engine/src/pipeline.rs`; `Game::look` in `crates/kvarts-recordd/src/daemon.rs`.
A slider that writes on every pointer step plays back its own late answers and seems to move by itself. The shared settings slider holds its number locally, saves once on release (wheel and keys: after a short rest) and lets go when the daemon confirms.
The daemon ignores a command that changes nothing and does not read its own writes again.
In the code: `SettingLevel` in `shell/qml/Kvarts/Controls`, `Core::save` in `crates/kvarts-configd/src/main.rs`.

## Tried and ruled out
- `pipewiresrc on-disconnect=eos`: KWin renegotiates the format right after the first picture, the source reconnects, and that property turns the reconnect into the end of the stream ("no picture came"). kvarts-wmd reports a stream that really closed.
- `videorate max-rate=60`: does nothing to a stream of variable rate (0/1); a 200 Hz monitor gave about 148 pictures a second.
- `videorate` with fixed framerate caps behind it: the caps reach pipewiresrc and break its negotiation ("not-negotiated"), so it silently fell back to the processor encoder at 138 % CPU.
Making only the daemon faster: a real change still costs about 40 ms (atomic write plus a full snapshot), too slow for a drag at 60 steps a second.

## Watch out
- Setting a GStreamer pipeline to NULL has been seen to hang for ever in futex_wait; nothing that matters may come after it.
- `mp4mux` is in gst-plugins-good. nv encoders need `rc-mode=vbr`; `glcolorscale` takes only RGBA; encoder timestamps are offset by about 1000 h, use the running time.
- Synthetic sources (`videotestsrc`) show none of these faults: test with the real screen through the installed service.
- ffmpeg prints "non monotonically increasing dts" when it checks such a file with its default frame rate handling; use `-fps_mode passthrough -enc_time_base demux`.
A bare `LevelRow` with `onMoved: Config.set(...)` brings the bug back.
The watcher must load the store under its lock, else a value set meanwhile is lost.
One burst of 60 writes once echoed for 56 s with the desktop widgets setting flipping between two values. It did not happen again and its writer was never found.
