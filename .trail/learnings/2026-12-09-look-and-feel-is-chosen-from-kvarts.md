---
title: "Look and feel is chosen from ready-made packages, not edited in the settings UI"
author: Kvarts
date: 2026-12-09
standing: true
id: l-5c0683c8
scope: repo
status: active
src: init-sessions
---

## Decided
- A complex in-UI window frame editor was half broken and too complex. The user wants KDE-style: Settings only picks packages with previews, installs from file or removes them, and customization means editing package files.
- In the code: Frames, panels, notifications, launchers, animations, wallpapers are packages in packages/<kind>/<id>/ with meta.toml (linked to ~/.local/share/kvarts/builtin; user ones in ~/.local/share/kvarts/<kind>). Do not add in-UI editors; add a package instead. Rust side: kvarts-config/src/packages.rs.

_From past Claude sessions here, Dec 9._
