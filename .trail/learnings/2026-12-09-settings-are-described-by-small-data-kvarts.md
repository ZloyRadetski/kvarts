---
title: "Settings are described by small data files, not hand-written UI code"
author: Kvarts
date: 2026-12-09
standing: true
id: l-b09880ce
scope: repo
status: active
src: init-sessions
---

## Decided
- So any new feature can get an option just by adding a manifest, and the themes can set defaults for any setting.
- In the code: Add a TOML manifest for new options; configd renders and re-runs apply commands when text changes. Themes in themes/*.toml may carry a [settings.<page>] table giving defaults; user value wins, reset returns to theme value.

_From past Claude sessions here, Dec 9._
