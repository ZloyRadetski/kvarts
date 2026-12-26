---
title: "Boot splash packages only describe pictures and a Plymouth script, and run no code of their own"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 12, tokens: 149113 }
id: l-5ba721c4
scope: repo
status: active
src: agent
touches:
  - slots.toml
---

## Decided
The boot splash is a slot like the others, so it can be swapped and configured. A package declares the images to draw and ships the Plymouth script; the platform draws them from the settings and passes the settings into the script.
The default look is black and white per the design rules; the older warm look with the red square is a second package. The user asked for maximum customization and approved this on 2026-12-14.
A login screen package is a plain item that receives a single object (users, sessions, keyboard layout, submit, power) and opens no windows. The host owns the window and the backend, so the preview in a window and the real login use the same package unchanged.
The login screen runs before any session, so it gets no daemons: an export step copies the chosen package, the built-in one, theme colours, translations and keyboard and monitor settings to a system folder. Only the theme and greeter settings are copied, because the others hold proxy and Wi-Fi passwords and the folder is world readable. A broken chosen package gives way to the built-in one, then to a text login.

## Tried and ruled out
A package shipping its own generator program: more freedom, but it would run unreviewed code on the way to a system-wide install.

## Watch out
Setting values end up in a script that runs as root at boot, so they are stripped of quotes, backslashes and control characters.
The generated script has not been run by Plymouth yet: only booting (or applying) shows a script error.
There is no live preview, only the package's picture.

In the code: scripts/kvarts-splash (build, apply, restore), packages/boot-splash/, settings/73-boot.toml, slot boot-splash in slots.toml.
Only the preview backend exists: nothing typed is checked. The real login through greetd is not built, and outside a session there is no config daemon, so settings and theme will have to be exported to a file the login user can read.
The package still sees the typed password, so third-party login packages need an explicit warning at install.

In the code: `slots.toml` (slot `greeter`), shell/greeter/shell.qml (host and object), packages/greeter/kvarts/, scripts/kvarts-greeter (preview; --shot with QT_QPA_PLATFORM=offscreen takes a picture without opening a window).
- Qt.quit() called while a package is still loading is ignored; quit from a short timer, or the next package appears only after the 20 s watchdog.
- A file that uses layer-shell windows cannot even be loaded offscreen, so the real windows are kept apart from the preview.
- A hung compositor has no fallback; switch to another console.
- Tested only against a fake greetd in a virtual compositor, never on a real boot.

In the code: `scripts/kvarts-greeter` (`export`, `session`, `ui`), `shell/greeter/shell.qml`, `shell/greeter/Screens.qml`, `shell/greeter/Page.qml`.
