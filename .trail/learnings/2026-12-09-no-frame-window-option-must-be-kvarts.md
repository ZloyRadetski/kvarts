---
title: "No-frame window option must be a KWin rule, not the default frame"
author: Kvarts
date: 2026-12-09
standing: true
id: l-4eca1bff
scope: repo
status: active
src: init-sessions
---

## Watch out
- Choosing no frame at first just switched KWin back to its default decoration. KWin 6.8 also rewrites rules in a newer format, so removing the rule by old keys failed.
- In the code: The kvarts-look decoration generator turns 'No frame' into a KWin rule with no decoration. Removal must handle KWin 6.8 format (`decorationpolicy`, `[General] Order`).

_From past Claude sessions here, Dec 9._
