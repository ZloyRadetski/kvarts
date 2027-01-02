---
title: "Super+D minimizes windows itself, because the window manager's own show-desktop mode hides our taskbar"
author: ZloyRadetski
date: 2027-01-01
branch: architecture
cost: { minutes: 123, tokens: 1202284 }
id: l-f69eebf2
scope: repo
status: active
src: agent
touches:
  - CHANGELOG.md
  - CHANGELOG.ru.md
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-config/src/store.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - i18n/ru.po
  - i18n/template.pot
  - scripts/kvarts-keyboard
  - settings/60-keyboard.toml
---

## Decided
"Show the desktop" is our own shortcut action: the window bridge script minimizes every window of the current desktop and brings them back on the next press. The taskbar's layer surface is also named `dock`, so the window manager's own mode (a hot corner kept from KDE) leaves the taskbar on screen.
Each part of the shell is a separate program, so none of its windows counts as part of the desktop the way Plasma's do: the native mode hides them all, and a notification or the launcher ends the mode.

In the code: kvarts/show_desktop in crates/kvarts-wmd/src/keys.rs, toggleDesktop in the kvarts-wm KWin script. The default Meta+D is taken only from KWin's "Show Desktop", never from another action.
The owner wants Win+D in Kvarts to work like their own personal script: minimize only the windows on the screen under the cursor, press again to bring them back. Not built yet; the shipped action still does every screen.
The user asked that everything they run that is not in Kvarts becomes the standard for every install, except three things:
the lone Super key keeps opening the launcher, Super+Shift+S keeps the region screenshot, and screen blanking times stay.
Personal programs are not part of Kvarts.

- The look is a separate built-in theme, because a style may not set fonts or shapes: those are read only from the
  person's own values or a theme file.
- The cursor is kept in the repository, because Arch has no official package for it.
- Layouts and touchpad tapping are kept by KWin, so a manifest default alone does nothing. They are applied at session
  start only while KWin's own files hold no choice.
- A new default key gives way to a key the person set or a program holds.
Every write of the keyboard layouts and key repeat is announced to the window manager. Without that the file held the new list while the running session kept the old one until the next login.
The user asked for the Updates page to update the system and every application. Kvarts' own applications (files, task manager, equalizer, settings) are parts of the Kvarts build and already come with a Kvarts update, so only system packages and Flatpak apps were added, under their own heading and their own button, apart from Kvarts' update with its rollback.
System packages are always upgraded as a whole (never new lists without an upgrade), and looked up with a tool that keeps a package list of its own, so looking never touches the system's list.
AUR packages are listed and not built: their recipes are meant to be read before they run, and a button cannot do that.
No notification for system updates: on a rolling distribution it would come every day.

## Tried and ruled out
- A tiny invisible desktop-type window in every shell process, so KWin treats them as the desktop: the launcher still ended the mode, and it cost about 100 MB of idle memory.
- Only renaming the taskbar's layer to `dock`: the taskbar stays, but notifications and the launcher still bring every window back.
A guard that spares the default key when another program holds it, looking only at the current holder: once any build of ours has taken the key, we hold it ourselves and the guard sees it as free. I also started a check of who held it before us, then reverted it believing Kvarts had taken the key long ago. That was wrong: the earlier manifest had no default for a borrowed action, so it never touched the key.
Taking the widget colours from the wallpaper, as the author has them: on the dark standard wallpaper the clock could not be
seen. The sound bars' idle line struck through the clock for the same reason, as that wallpaper has no subject to go behind.
On KWin 6.8.4, asking KWin to reconfigure and sending the keyboard reload signal both left the old layouts, checked in a hidden KWin.

## Watch out
- The bug did not show on the developer's own machine, because a personal KWin script there holds Meta+D. Check shortcuts on a clean profile, not only on that machine.
- KWin learns a layer surface's window type only from a fixed list of scope names; any other name is an ordinary window.
- The showDesktop D-Bus call is undone when its caller exits; in a test invoke the shortcut through kglobalaccel instead.
Before claiming an older history for a taken key, read the manifest from before the change. The saved list of taken keys only proves who had it before us, not when we took it.

In the code: `spare_default` in `crates/kvarts-wmd/src/keys.rs`, saved holders in `~/.local/state/kvarts/shortcuts-saved.json`, `toggleDesktop` in `kwin/scripts/kvarts-wm/contents/code/main.js`.
A default that is also written as a fallback in a daemon has to change in both places. The replay recording that is now on
by default takes about 1.4 GB of memory.

In the code: themes/charcoal-cut.toml; rices/kvarts/settings.toml and rices/kvarts/widgets/; `first_choices` in
crates/kvarts-configd/src/main.rs; cursors/Bibata-Modern-Classic and session/install.sh.
A write of the value the file already holds announces nothing. To push a list the file already has into a KWin that missed it, write a different value first.
Try such a change in a hidden KWin in the sandbox: it does not touch the person's keyboard.

In the code: scripts/kvarts-keyboard (`kwriteconfig6 --notify`), test `the_keyboard_is_written_so_that_kwin_hears_it` in crates/kvarts-configd/src/main.rs.
A phase that only installs packages must not count as a broken Kvarts update after a power loss; each new phase has to be added both to the "broke off" test and to the settling of leftover state.
The real upgrade was not run by the assistant: it changes the user's system and asks for a password.
In the code: crates/kvarts-update/src/system.rs, Run::broke and Updater::settle in crates/kvarts-update/src/main.rs; checkupdates (pacman-contrib), pacman -Syu --noconfirm, flatpak update, paru/yay -Qua.
