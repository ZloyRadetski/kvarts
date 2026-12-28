---
title: "A sudden return to the login screen was the snow effect crashing the window manager, not a reboot"
author: ZloyRadetski
date: 2026-12-26
branch: architecture
cost: { minutes: 11, tokens: 131876 }
id: l-8f23778d
scope: repo
status: active
src: agent
touches:
  - kwin/snow/kvarts-snow.cpp
  - crates/kvarts-wmd/src/lamp.rs
  - kwin/motion/kvarts-lamp.cpp
  - packages/panels/kvarts/Main.qml
  - Cargo.lock
  - crates/kvarts-config/Cargo.toml
  - crates/kvarts-config/src/fswatch.rs
  - crates/kvarts-config/src/icons.rs
  - crates/kvarts-config/src/lib.rs
  - crates/kvarts-ctl/src/icons.rs
---

## Decided
The snow effect skips closed windows when it looks for an open menu. Closed windows stay in the window manager's list while their closing animation plays, and its own internal windows have already lost their Qt window by then, so asking them about a popup crashes the whole session.

The old effect was unloaded from the running session after the fix was installed; the user was asked to log in again to get the new one.

In the code: `within()` in `kwin/snow/kvarts-snow.cpp` checks `isDeleted()` before `hasPopupGrab()`. Both crashes had the stack `QWindow::flags` <- `InternalWindow::hasPopupGrab` <- `kvartssnow.so`.
The lamp goes to the middle of the lower edge only when the window manager was never told where the icon is. After a window manager crash the bridge kept running, but its thread for icon positions had ended with the broken connection. The thread now connects again by itself.

The old targets are not kept: a new window manager gives windows new ids, and the panel reports its icons again.

In the code: `keep()` in `crates/kvarts-wmd/src/lamp.rs`; the fallback to the middle is in `start()` of `kwin/motion/kvarts-lamp.cpp`; the panel's report is in `packages/panels/kvarts/Main.qml`.
The taskbar and launcher kept an old icon because each looked it up once and kept the answer for good. Now one shared file watcher tells when an application entry, an icon or the theme changes: the window service looks up the icons of open windows again and tells all shell parts to look at the disk again, and the search re-reads its applications. A watcher was chosen over checking on a timer because an idle desktop then does no work.

In the code: `kvarts_config::fswatch::watch` with `icons::watched` / `icons::watched_entries`; `Event::Icons`; `Icons.refresh()`, `Icons.app(id)`, `Icons.url(path)` in `Icons.qml`; `kvarts-ctl icon --stamp app:ID`.

## Watch out
- Any effect that walks the full window list must check for closed windows before asking anything else.
- "The system rebooted" can be a window manager crash: compare `uptime` with `coredumpctl list` first.
- The cause comes from the crash reports and the code. The crash was not reproduced, and the snow physics tests do not cover it.
- Loading the effect again in the same session was not tried; it may bring back the old code still held in memory.
- Checked with the old and the new bridge in a hidden KWin that was killed and started again: only the new one reconnected. The lamp itself was not watched on screen.
- For such a test give the bridge its own bus, home and runtime folder, and set `KVARTS_LAMP_DEBUG=1` to see the connection in its output.
- Any other long-lived connection to the window manager needs the same care: reconnect, or exit with an error so systemd restarts the service.
- Qt keeps a picture under its URL, so a file replaced at the same path shows the old picture. The URL gets a number (`?r=1`) that grows only when that file was replaced, because otherwise every icon would be loaded again after each install.
- Icons of actions and menus (`Icon.qml`) get new paths after a refresh, but not the number in the URL.
- Checked with the real icon component in a hidden window and with the live services, not by a picture of the panel.

## Tried and ruled out
- Ending the whole bridge so systemd starts it again, as the session service does: not chosen, because the bridge holds other state and only this thread was affected.
- Relying on Quickshell's DesktopEntries: fails with an entry edited in place, because it only notices files added, removed or replaced by a rename.
- Comparing the change times of the application folders: fails because they stay the same when a file inside is edited in place, and they say nothing about icon pictures.
