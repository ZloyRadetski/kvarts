---
title: "Message boxes of GTK 3 programs are restyled as Kvarts cards, and the Default GTK theme is really Adwaita"
author: Kvarts
date: 2026-12-23
branch: architecture
cost: { minutes: 13, tokens: 152947 }
id: l-33b4856d
scope: repo
status: active
src: agent
touches:
  - docs/CUSTOMIZING.md
  - scripts/kvarts-look
  - crates/kvarts-ctl/src/main.rs
  - crates/kvarts-shelld/src/main.rs
  - docs/ARCHITECTURE.md
  - kwin/mouse/build.sh
  - scripts/kvarts-greeter
  - session/systemd/kvarts-autostart.target
  - session/systemd/kvarts-desktop-ready.service
  - session/systemd/kvarts-kwin.service
---

## Decided
- Electron's "Save the changes?" box is a GTK 3 message box built inside the program, so it is restyled to match our Qt dialogs, not replaced.
- The style is added only when the GTK theme is "Default"; any other chosen theme keeps its own dialogs. It uses only named colours, so it follows the colour scheme.
- "Default" is passed to programs as Adwaita: GTK 3 has no theme called Default and silently falls back to the light one, ignoring the dark preference.
- The Kvarts look of GTK windows is added to the user's own style file and applies by itself while the GTK theme is "Default". The user asked for "our windows", made the way the save dialog was.
- The shapes copy our Qt style; only named colours are used, so light and dark schemes both work.

## Tried and ruled out
- Letter-spacing on the buttons, as in the shell: GTK 3 leaves it out of a label's minimum width, so "Don't Save" reserves two lines and all labels sit too high. A minimum button width does not help.
- Capital labels: GTK 3 styles have no text-transform.
- A selectable "Kvarts" GTK theme built over Adwaita: the user stopped it.

## Watch out
- Checked with a test GTK 3 message box, not in VSCodium itself. Open programs need a restart to read the new style.

In the code: scripts/kvarts-look (gtk_dialogs, the `gtk` case), marked block kvarts-dialogs in ~/.config/gtk-3.0/gtk.css. To test off the user's screen: a temporary HOME with a stub gsettings, `broadwayd :7`, GDK_BACKEND=broadway, and draw the dialog to a PNG with cairo.
- libadwaita programs read the same GTK 4 file, so every change must be checked in a libadwaita window too.
- Menus cannot be checked on the broadway test display. In a hidden KWin, our Qt platform theme must be off, or KWin and the portal wait for each other and screenshots time out.
- Flatpak programs do not see this file.

In the code: gtk/common.css, gtk/gtk3.css, gtk/gtk4.css, scripts/kvarts-look (`gtk` case, block kvarts-widgets). Hidden KWin: `env -u QT_QPA_PLATFORMTHEME`, KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1, `kwin_wayland --virtual`.
