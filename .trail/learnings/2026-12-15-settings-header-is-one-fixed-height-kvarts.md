---
title: "Settings header is one fixed height, with a serif title and a halftone bust, in the editorial style of Ryoku"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 9, tokens: 77485 }
id: l-f11b7471
scope: repo
status: active
replaces: l-c4951a0b
src: agent
touches:
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-settings/ui/heroes/README.md
  - crates/kvarts-settings/ui/heroes/antoninus.png
  - crates/kvarts-settings/ui/heroes/herodotos.png
  - crates/kvarts-settings/ui/heroes/matron.png
  - crates/kvarts-settings/ui/heroes/orator.png
  - crates/kvarts-settings/ui/heroes/youth.png
  - fonts/CormorantGaramond.ttf
---

## Decided
The user takes Ryoku's settings as the model to learn from, not to copy. The header is 200px on every page: its height must never depend on scopes or tabs, because pages of different heights were the first complaint. It has a serif title (Cormorant Garamond, shipped in fonts/), a mono subtitle, outlined mono tab chips and Files at the right. A halftone bust is cut by the bottom hairline, with the page's Roman numeral in the serif, large and faint behind it.
Small labels are mono capitals with tracking again (section headings, sidebar groups, buttons, status). The earlier sentence-case pass read as bland. Case is presentation only: the translation keys stay sentence case, and Slint applies to-uppercase().
Ours, not Ryoku's: Roman numerals and Greek-Roman busts in place of kanji, and no fake telemetry.

## Watch out
- Text in an `if` condition inside the window resolves `parent`, `top` and `right` oddly: name the element (`mast :=`) and write enum values in full (TextVerticalAlignment.top).
- `spectacle -a` captures whatever window is active, which may be the user's fullscreen video.

In the code: crates/kvarts-settings/ui/app.slint (`mast`, Bust, Cap, FootBtn), fonts/CormorantGaramond.ttf.
In the settings window, a HorizontalLayout of fixed-width chips has a minimum width equal to the sum of the chips. That minimum climbs through the plain Rectangles around it up to the window. When the window is narrower, Slint lays the page out at that minimum anyway and cuts it off on the right. It looks like "everything is shifted and clipped", not like a layout error.
Fix: set `min-width: 0px` on the container, and measure the row with an invisible copy (`visible: false`) to choose between buttons and a Dropdown.

In the code: crates/kvarts-settings/ui/app.slint, `mast` (seg-m, tabs-m, tabs-fit, seg-fits).
To check another size, resize your own window with a one-off KWin script (workspace.windowList, frameGeometry, activeWindow). The first screenshot after a resize can show a stale frame, so take a second.
