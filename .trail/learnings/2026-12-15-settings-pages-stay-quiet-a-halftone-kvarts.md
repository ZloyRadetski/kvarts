---
title: "Settings pages stay quiet: a halftone bust in the header is the one picture, chrome is sentence case"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 8, tokens: 141138 }
id: l-c4951a0b
scope: repo
status: active
replaces: l-f4677afb
src: agent
touches:
  - crates/kvarts-settings/ui/app.slint
  - settings/00-groups.toml
---

## Decided
Each settings page still gets its look from hints in its manifest (`layout`, `preview` on a section; `hero` on a page or its group), never from page-specific window code.
The first take (numeral plate with hard shadow, gold tag chips, Greek-key rule, mini desktop, uppercase tracked labels, 700 weights) was rejected by the user as "AI-looking and overloaded". They asked for the unslop approach and gave a reference: dark empty space, a halftone classical bust, a thin circle with a crosshair, tick marks, hairlines, a giant faint glyph.
So the header is now: title (30px, 500) and subtitle on the left; on the right a halftone bust, a thin circle, a "+" and ticks; the page's Roman numeral huge in Pal.sheet behind them; plain text tabs on the bottom hairline. Everything in the chrome is sentence case, weights 400/500, one accent (selection bar, active tab, sliders).

## Watch out
- The busts are Met Open Access (CC0) photos turned into white dots on transparency, colourised by Pal.ink. The converter was a one-off script: dots on an offset 5px grid, radius from brightness after a contrast curve, bottom 18% faded out.
- UI strings had all-caps msgids ("SAVE", "FILES"); they were renamed to sentence case in code and ru.po. Some short ones ("Settings", "Enabled", "Profile", "Revert") already existed, so the duplicate po entries had to be dropped.
- Screenshots with `spectacle -a` capture the active window. If the user has something else in front (e.g. a fullscreen video), you get that instead, so do not retry blindly.

In the code: crates/kvarts-settings/ui/app.slint (Bust, masthead `mast`, SwatchTile, Ruler), settings/00-groups.toml `hero`, crates/kvarts-settings/ui/heroes/.
