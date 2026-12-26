---
title: Player cover falls back to the YouTube thumbnail because Firefox sends no cover for YouTube tabs
author: Kvarts
date: 2026-12-15
branch: architecture
cost: { minutes: 1, tokens: 54074 }
id: l-49875754
scope: repo
status: active
src: agent
touches:
  - shell/qml/Kvarts/Media.qml
  - crates/kvarts-sessiond/src/main.rs
---

## Decided
When a player sends no cover, the shell builds one from the page address if it is a YouTube watch link. The timer notifications are sent only when the user sets or cancels the timer, not when it runs out or is dropped after sleep, because those paths also change the timer.

## Tried and ruled out
Blaming the widget or taskbar drawing: both just show the cover from the media service, and Firefox's data for a YouTube tab had no cover field at all.

## Watch out
Not tested in a running session, only built. Players with no cover and not on YouTube still show an empty square.

In the code:
- shell/qml/Kvarts/Media.qml: `art` falls back to https://i.ytimg.com/vi/<id>/hqdefault.jpg using `xesam:url`.
- crates/kvarts-sessiond/src/main.rs: notify calls sit in the `on_cmd` handler, not in `set_timer`.
