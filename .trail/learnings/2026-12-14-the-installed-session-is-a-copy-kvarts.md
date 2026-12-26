---
title: "The installed session is a copy of the repo, never links into it, so scripts and binaries always come from one build"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 3, tokens: 71738 }
id: l-e7ec056d
scope: repo
status: active
src: agent
touches:
  - session/install.sh
---

## Decided
The installer copies every file (QML, KWin script, settings manifests, packages, units) next to the binaries it has just built, and restarts a running session's services. Repo edits reach the session only through the installer.
Why: global shortcuts vanished after a system update and reboot. The update was only the trigger. The reboot loaded the edited KWin script from the repo (shortcut registration removed from it) against older installed binaries (registration not yet in the window service), so nobody registered the keys.

## Tried and ruled out
The library update of the shortcut service was not the cause. The same old binaries also rejected the newer settings manifest at login ("unknown variant"), which is the sign of this mismatch.

## Watch out
Editing QML or manifests no longer changes the running session by itself. Run the installer.

In the code: session/install.sh (`put`), `KVARTS_NO_ROOT=1 session/install.sh` for a user-level reinstall.
