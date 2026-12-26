---
title: Wobbly windows must not wobble on a move that starts right after a resize
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 18, tokens: 247758 }
id: l-1a2b9afd
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-wmd/src/main.rs
  - crates/kvarts-configd/src/main.rs
  - shell/qml/Kvarts/Windows.qml
---

## Decided
With "wobble while moving" off, a move that starts shortly after a resize reloads the wobbly effect. KWin keeps the window in the effect until the resize wobble settles, and every move step in that time wobbles it too.
In the code: the KWin window script reports it (MoveAfterResize), the window service reads MoveWobble from kwinrc and unloads and loads wobblywindows.
When Kvarts turns the maximize animation on, it turns the third-party "Geometry Change" KWin effect off. Both animate the same resize, and fast maximise and restore left artefacts. A user coming from Plasma often has that effect on with the stock maximize off.
In the code: scripts/kvarts-kwinfx, effect kwin4_effect_geometry_change.
The session script exports _JAVA_AWT_WM_NONREPARENTING=1. KWin leaves X11 windows unreparented and Java then drops the size events: the frame grows while the picture stays at the old size. startplasma sets this, so it only shows outside Plasma.
In the code: `session/kvarts-session` (the export and the VARS list passed to systemd).
When a setting is changed by hand over the config socket, also run its apply command yourself. Observed with `look.icons`: the value was saved, but no apply ran (`on_cmd` in `crates/kvarts-configd/src/main.rs` saves and publishes, and does not call `apply_changes`).
In the code: run `kvarts-look icons <theme>` afterwards.

## Tried and ruled out
Turning resize wobble off together with move wobble: they are separate settings the user can choose.

## Watch out
The D-Bus path was checked on the host; the drag itself still needs a person with a mouse to confirm.
Turning it off also drops its animation for tiling. The artefacts have not yet been confirmed gone by eye.
/usr/local/bin/kvarts-session is a root-owned copy, not a link: a repo edit needs installing again. A running app keeps its old environment until it is fully quit.
Other things startplasma sets for the session may be missing the same way; check it first when an app misbehaves only under Kvarts.
`~/.config/kvarts/task-order` is compared with `norm()` keys from `shell/qml/Kvarts/Windows.qml`: lowercase, trailing `.desktop` cut. A line like `com.ayugram.desktop` or a mixed case id never matches and that icon drifts to the end. `pinned-apps` takes the ids as they are.
A window whose app id differs from its desktop file joins the pin only when StartupWMClass names the window's real class.
