---
title: "Menus of GTK 4 programs can be taken over by the shell: a prototype did it on Ghostty"
author: Kvarts
date: 2026-12-25
branch: architecture
cost: { minutes: 55, tokens: 511887 }
id: l-c0f7abcd
scope: repo
status: active
src: agent
touches:
  - gtk/gtk4.css
  - gtk/module4/kvarts-menu.c
---

## Decided
The user wants the shell's own menu in other programs, not a restyled native one. The program keeps the keyboard and runs the action itself; the shell only draws the rows and returns which one was picked. GTK 4 dropped GTK_MODULES, but it still loads every library of <GTK_PATH>/4.0.0/immodules at start, so a module gets in without LD_PRELOAD and replaces the `show` of GtkPopoverMenu.
In the code: gtk/module4 (prototype, not installed; does nothing without KVARTS_MENU_PICK).
The user wants the menus of other programs to be literally the Kvarts menu, not the program's own menu with a Kvarts theme. For GTK 4 a small module inside the program sends the rows out and gets back only a row number; the program runs the action itself and keeps the keyboard, so nobody can make it do something that was not in its menu.
The window manager daemon passes the menu on (not the shell supervisor): it already knows the active window and the pointer, which saves a hop. Only the active window's process may open a menu.
Positions are sent relative to the pointer, because a Wayland program does not know where its window is.
A menu of a window hidden from recordings is hidden too, and this is set before the shell hears of the menu.
In the code: gtk/module4/kvarts-menu.c, crates/kvarts-wmd/src/menu.rs (menu.sock), menuSpot() in the KWin script, AppMenus.qml, MenuHost.qml, the shared PopupMenu.qml. GTK_PATH is set in session/kvarts-session.
Menus of Qt Widgets programs are drawn by the shell's own menu. The program's menu is really open, only kept off the screen, so waiting code, "about to show" and "triggered" work as the program expects. Submenus are read when the user unfolds them, because file managers fill them on opening and "Copy to" is as deep as the disk.
Rows made of buttons only (Dolphin's folder colours) became a row kind of the shared menu, side-by-side buttons, instead of a reason to fall back to the program's own menu.
In the code: qt/menu/kvarts-menu.cpp (WA_DontShowOnScreen in the Show event), menu-client/kvarts-menu-client.h shared by GTK and Qt, MenuRow lazy/strip/checkable/icon.

## Tried and ruled out
Styling only: the user refused it, it stays as the fallback. A signal hook on "show" cannot stop the native menu, replacing the class method can.
Restyling GTK's menus with CSS: the user rejected it, it is not our menu.
A limit of 100 ms for the shell: the first menu took up to 97 ms on a busy computer, so it is 150 ms now; after that GTK shows its own menu.
Falling back whenever a menu holds a QWidgetAction: KDE's ordinary submenus are QWidgetActions as well, so nearly every Dolphin menu would have stayed native. Only a widget that is really in the menu counts.
A limit of 150 ms before the program shows its own menu: the first menu on a busy machine takes longer and the foreign menu flashed up; it is 250 ms now.

## Watch out
- A menu that was never shown emits no `closed`; send it by hand before the row's `clicked`, or Ghostty does not take its focus back.
- Shell menus of a window hidden from screen recording would be recorded: the veil must hide them too before this ships.
- `.background` colours in the GTK CSS also hit popover windows, which are larger than their card: that was the dark rectangle around menus.
- install.sh copies the GTK CSS but does not rewrite the live gtk.css; run the `kvarts-look gtk` command of the setting afterwards.
- Checked with a private KWin (--virtual) on a private bus without service folders; with the normal ones the nested portal tries to start the host's daemons.
The layer window of these menus is named "tooltip"; the KWin script and the veil effect recognise it by that type, by quickshell and by the empty caption.
Programs started before the module was installed keep their own menus until they are restarted. KVARTS_MENU=0 switches it off for one program, KVARTS_MENU=debug prints how long menus took.
When falling back, the menu window's geometry has to be set again: Qt does not pass it on while the menu is kept off the screen, and the menu appears tiny in the corner.
Menu bars, QML menus and menus with sliders keep the program's own look for now.
Menus of a program that was already running stay native until it is restarted; Ghostty runs as a user service that outlives its windows.
