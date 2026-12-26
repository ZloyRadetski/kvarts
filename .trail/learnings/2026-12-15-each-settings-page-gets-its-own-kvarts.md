---
title: "Each settings page gets its own look from hints in its manifest, not from page-specific window code"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 7, tokens: 112238 }
id: l-f4677afb
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - crates/kvarts-settings/ui/halftone.svg
  - crates/kvarts-settings/ui/meander.svg
  - docs/ARCHITECTURE.md
  - i18n/ru.po
  - i18n/template.pot
  - settings/16-colors.toml
  - shell/greeter/shell.qml
---

## Decided
The user wanted every settings page and package page to look distinct (neo-brutalist editorial, halftone, antique motifs). That look comes from a small set of shared layouts that a manifest picks by name, so new packages keep getting a page with no UI code, and an unknown name falls back to plain rows. The table of contents shows one section at a time instead of scrolling to it, because Slint gives no easy way to scroll a Flickable to a section inside nested layouts.
Roman page numerals follow the sidebar order and section § numbers follow manifest order; neither is written in manifests.

## Watch out
Lower sections cannot be reached by a screenshot of a freshly opened window. To check them, run the settings app against a trimmed copy of the manifests that keeps only those sections.
Text drawn inside samples (desktop miniature) is not translated, so it uses bars instead of words; the font specimen mixes scripts on purpose.

In the code: manifest keys `layout = "swatches" | "instrument"`, `preview = "shape" | "fonts"` on a section, `hero = "palette"` on a page (crates/kvarts-config/src/schema.rs; components SwatchGrid, InstrumentRow, ShapeSample, FontSample, PaletteStage in crates/kvarts-settings/ui/app.slint).
Check lower sections: `KVARTS_SETTINGS_PATH=<dir with 00-groups.toml and a trimmed page manifest> kvarts-settings colors`, then `spectacle -b -n -a -d 2500 -o shot.png`.
Next planned step (not done): a shared "exhibit" template for package pages (gallery with the chosen package on a pedestal, live preview of its settings).
