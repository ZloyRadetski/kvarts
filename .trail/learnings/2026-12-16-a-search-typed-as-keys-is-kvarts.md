---
title: A search typed as keys is not also searched as text
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-aca21f10
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-keys/src/query.rs
  - crates/kvarts-settings/src/main.rs
---

## Decided
In the settings search, a query with a modifier or a "+" ("super + L", "win alt +") looks only at bound keys. A lone named key ("print", "f5") looks at both keys and text. Words that are not keys are searched as text, in any order.
## Tried and ruled out
Matching keys and text together for every query: the text haystack holds the setting key, which for system actions contains "kwin", so "win" would match every KWin action.
## Watch out
Checked by unit tests only, not by typing in the settings window.
In the code: crates/kvarts-keys/src/query.rs (KeyQuery, only_keys); search_hit in crates/kvarts-settings/src/main.rs.
