---
title: Kvarts has its own password agent because the Quickshell one loses requests
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 20, tokens: 382976 }
id: l-783c07f4
scope: repo
status: active
replaces: l-801a993e
src: agent
touches:
  - session/install.sh
  - themes/graphite.toml
  - packages/launchers/kvarts/Main.qml
  - shell/qml/Kvarts/Controls/Fx.qml
  - docs/DESIGN.md
  - shell/qml/Kvarts/Theme.qml
  - crates/kvarts-settings/ui/app.slint
---

## Decided
- A Rust service is the session's polkit agent; the password window only draws. Requests queue, so none is lost. KDE's agent stays off.
- polkit's helper is started only after the user confirms, so closing the window is not a failed login. The cost: fingerprint-like methods do not begin until an empty confirm.
- The window shows the keyboard layout with a switch: a password typed on another layout looks exactly like a wrong one.
- Only the password slot's process may connect to the agent's socket.
- The default look follows Ryoku: black, warm white, hairlines, corner radius 6, Space Grotesk and Space Mono, a white accent.
- The fonts live in the repo and the installer links them. A theme that only names a font silently renders in Noto on a clean system, which is what the test VM had been doing.
- Both Ryoku faces lack Cyrillic, so a fontconfig rule puts Onest and IBM Plex Mono behind them.
- The launcher opens as the search header alone and grows on typing, on Down or on a filter; Down is how power and the frequent programs are reached.
Every menu, card and dialog is built from the shared controls and takes its sizes from the theme singleton, because each surface had its own rows, fonts and corners and the user wants one look. The chosen item is always inverted (light plate, dark text). An applet menu gets its size when it opens and scrolls inside.

## Tried and ruled out
- Quickshell 0.3.2's built-in agent: a second request replaces the first, which is never answered; QML cannot work around it.

## Watch out
- A correct password has not yet been seen to work end to end in the VM; check the journal, not a transient unit's state.
- The nested test session cannot register an agent: it shares the host's logind session.

In the code: crates/kvarts-authd/src/main.rs, crates/kvarts-authd/src/helper.rs, shell/qml/Kvarts/Auth.qml, packages/polkit/kvarts/Main.qml.
- An animation with a shader draws the popup into a layer of exactly its size: a shadow or anything else that sticks out vanishes until the animation ends. Keep it inside the animated item.
- A screenshot taken just as someone types catches the launcher half grown.

In the code: fonts/, session/fontconfig-kvarts.conf, session/install.sh, themes/graphite.toml, packages/launchers/kvarts/Main.qml, shell/qml/Kvarts/Controls/Fx.qml.
The stretched look the user complained about is believed to come from resizing a mapped popup; that cause was never proven. Do not make a menu grow with its content again.

In the code: shell/qml/Kvarts/Controls/{Surface,MenuRow,PanelPopup}.qml, shell/qml/Kvarts/Theme.qml, docs/DESIGN.md §9. The Slint settings window mirrors the same rules by hand in crates/kvarts-settings/ui/app.slint.
