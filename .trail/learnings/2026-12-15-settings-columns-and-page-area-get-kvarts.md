---
title: "Settings columns and page area get fixed widths, so no control can push them past the window"
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 6, tokens: 82797 }
id: l-24a9f988
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-settings/ui/app.slint
---

## Decided
The scrolling page area and both columns get an explicit width. Choice buttons turn into a list when their full labels do not fit the card.
Why: otherwise the widest control sets a minimum and the right column is cut off, and long button labels are shortened to a few letters.

## Tried and ruled out
Fixing only the two columns: the whole page then got cut at the content width, because a fixed-width child also limits the width of its non-layout parent.

## Watch out
A hidden element used only for measuring must sit in a zero-size box, or it limits the width of the card too.

In the code: crates/kvarts-settings/ui/app.slint (RowView seg-m / buttons-fit, page Flickable width, SecColumn widths).
