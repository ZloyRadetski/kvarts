---
title: Dock icons replayed their appear animation whenever any window moved
author: Kvarts
date: 2026-12-09
standing: true
id: l-ef360aa6
scope: repo
status: active
src: init-sessions
---

## Watch out
- The list of app groups was rebuilt on every window event, so every icon was recreated during drags. A first fix never took effect because files were copied to the wrong VM directory.
- In the code: Wm.qml exposes a stable list of app keys that changes only when an app appears, disappears or reorders. Animate only on creation, and keep the slot number outside the animated item. The shell in the VM reads /home/kv/kvarts/shell/kvarts.

_From past Claude sessions here, Dec 9._
