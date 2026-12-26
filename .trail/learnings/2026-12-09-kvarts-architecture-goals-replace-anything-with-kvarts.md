---
title: "Kvarts architecture goals: replace anything with QML packages, all own UI on bare KWin, profiles and per-monitor settings from the start"
author: Kvarts
date: 2026-12-09
branch: master
cost: { minutes: 1, tokens: 1556 }
id: l-82f6520f
scope: repo
status: active
src: agent
touches:
  - docs/PHASE0.md
---

## Decided
- Audience: ordinary users get a polished default; ricers get the best platform. Anything (panel, launcher, notifications, lock screen, login, OSD, window switcher) is replaceable without recompiling.
- Only KWin is taken from KDE; every other UI part is Kvarts' own.
- Third-party components are written in QML + JS. Packages declare permissions and the user confirms them.
- Package API may break (speed of development over compatibility), but manifests carry an api version so outdated packages are swapped out up front.
- A change restarts only the affected part. A crashed/incompatible package is replaced by the default one for its slot, with a notification.
- Snapping only, no tiling.
- Multi-monitor (different panels/wallpapers per screen) and profiles (work/games/...) must be in the settings model from the start.
- Package options: manifest-driven by default; a package may ship its own QML settings page for complex cases.
- Proposed model (user asked for a recommendation): slots (roles with a default package each) + design tokens from the theme + settings layers: defaults → global theme → profile → monitor → user overrides kept apart from packages. Sharing: a profile is settings plus a list of package ids/versions/sources; a catalog backed by a git index comes later.
- Every feature is built as a package on the platform (platform and features grow together).

## Tried and ruled out
- Tiling modes: not wanted, snapping is enough.
- Strict compatibility promise for package API: dropped, too slow for a solo developer.

## Watch out
- QML cannot be sandboxed in-process: permissions are declarations, not security. Real limits only for parts running as separate processes through Kvarts services.
- The whole shell is currently one Quickshell process, so a hung package freezes everything; per-part restart and auto-replace need slots split into separate processes.
- KWin has no ext-session-lock; its own lock screen needs KWin-side work. KWin still depends on KDE Frameworks.

In the code: docs/PHASE0.md (lock-screen findings), settings/*.toml (manifest-driven settings), packages/ (current package kinds).
