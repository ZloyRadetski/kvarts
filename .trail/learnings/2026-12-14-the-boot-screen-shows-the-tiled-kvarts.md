---
title: "The boot screen shows the tiled Kvarts mark, and Settings has its own gear icon"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 4, tokens: 53939 }
id: l-a0e23430
scope: repo
status: active
src: agent
touches:
  - session/install.sh
  - crates/kvarts-settings/ui/kvarts-logo.svg
  - crates/kvarts-config/src/packages.rs
  - session/kvarts-portals.conf
---

## Decided
The boot splash (both splash packages) uses the Kvarts mark on its dark tile, and the Settings app uses a separate gear icon, because the user supplied these two pictures and asked for exactly this, replacing the placeholder mark and the generic theme icon.
After adding a slot or a helper script, rebuild and reinstall for the user before judging it on the host, because settings pages and packages are symlinked from the repo and update at once, while programs and scripts are copies and stay old.
The KDE portal backend alone gets the desktop name KDE, because it offers screen sharing, screenshots, remote control and global shortcuts only under that name. Discord's share button did nothing without it.
Remove only the Plasma desktop, applets and its settings tools, and keep plasma-workspace, because the KDE portal backend depends on it and screen sharing goes through that backend.

## Watch out
- The splash ink colour no longer recolours the mark, because the supplied picture has fixed colours.
- Change both splash packages and their previews together, because each keeps its own copy of the mark and the preview draws it again by hand.
- A changed splash shows at boot only after it is applied again, because it is copied into the system and the initramfs; this asks for a password.

In the code: packages/boot-splash/*/{logo.svg,preview.svg}, session/kvarts-settings.svg (installed by session/install.sh), `kvarts-splash apply`. The Settings window header logo is a different file (crates/kvarts-settings/ui/kvarts-logo.svg) and was left as it was.
- The same cause made the splash command "not found": it had never been copied into the user's bin folder.
- A running configuration service keeps the old program until it is restarted or the user logs in again, because copying a file does not restart it.

In the code: `KVARTS_NO_ROOT=1 session/install.sh` (no password), SHELL_KINDS in crates/kvarts-config/src/packages.rs, settings/73-boot.toml.
- The setting applies only after the backend restarts (or a new login), because a running process keeps its old environment.
- To check without touching the session, run the backend on a private bus with each desktop name and list its interfaces.

In the code: session/systemd/portal-kde.conf (linked by session/install.sh as a drop-in), `dbus-run-session`, `busctl --user introspect org.freedesktop.impl.portal.desktop.kde /org/freedesktop/portal/desktop`. The journal says: No such interface 'org.freedesktop.impl.portal.ScreenCast'.
- ddcutil is installed only as a dependency of powerdevil, so it must be marked explicit before removal, otherwise monitor brightness stops working.
- Removing plasma-desktop leaves a Plasma entry in the session list that no longer works, because the entry belongs to plasma-workspace.

In the code: session/kvarts-portals.conf (backend order), session/systemd/portal-kde.conf, `pacman -D --asexplicit ddcutil`, `pacman -Rs --print` for a dry run.

## Tried and ruled out
- The Boot and login page manifest and the packages were fine: the page showed titles but no cards because the installed Settings program predated the two new package kinds.
- Empty KDE application database because there is no menu file: ruled out, because a database built without one still listed the portal and its permissions.
- Renaming the whole session to KDE: rejected, because other programs would then treat Kvarts as Plasma.
