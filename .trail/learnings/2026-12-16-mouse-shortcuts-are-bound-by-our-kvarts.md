---
title: "Mouse shortcuts are bound by our own KWin effect, so window actions never hit the taskbar or wallpaper"
author: Kvarts
date: 2026-12-16
branch: architecture
id: l-c2ec01c8
scope: repo
status: active
replaces: l-629bf56b
src: agent
touches:
  - crates/kvarts-wmd/src/keys.rs
  - settings/75-shortcuts.toml
  - crates/kvarts-keys/src/names.rs
  - crates/kvarts-settings/src/shortcuts.rs
  - docs/CUSTOMIZING.md
  - kwin/mouse/build.sh
  - kwin/mouse/kvarts-mouse.cpp
  - crates/kvarts-keys/src/accel.rs
  - crates/kvarts-keys/src/lib.rs
  - crates/kvarts-settings/src/main.rs
---

## Decided
Super/Alt + mouse button or wheel is a shortcut like a key, because the user wanted any action on extra buttons. A small KWin effect binds them through KWin's public effect calls for pointer and axis shortcuts, because that needs no private input filter. Window actions apply only to a normal window under the pointer, because KWin's own close also hit the panel and wallpaper. Modifiers stay Super/Alt because an ordinary letter would have to be held back while typing. KWin's own modifier+button bindings are off during a Kvarts session, otherwise they would still fire for an unbound button.
The user asked to move the whole title bar mouse section to the shortcuts page with the rest, so a title bar click is one more trigger of an action, because then one trigger can only belong to one action and the same recording sheet serves keys, buttons and the title bar. A click without Super or Alt on the middle or right button or the wheel records it, because KWin's own title bar bindings are still what runs it.
The user expects every window action with Super to hit whatever is under the pointer. It had been done by a KWin script of their own, and stopped working once Settings gave those keys to KWin's actions, because KWin's window actions only know the active window. Kvarts now does it itself: the effect registers a twin of each window action and the window daemon gives the Super keys to the twin. Keys without Super keep acting on the focused window, because Alt+F4 is expected to.
- The shortcuts page builds rows at runtime for any action no manifest names, because programs and user scripts register their own keys and no list in the repo can keep up.
- Only programs that are running get rows, because keys of inactive components (all of Plasma's inside a Kvarts session) do nothing and would look assigned.
- The applier reads only the stored choices; untouched actions are never borrowed, so the shared Plasma shortcut file stays as it was.

## Tried and ruled out
KWin's native bindings, because they offer three buttons and few actions, and close reaches the shell's layer windows.
Recording the title bar left button, because a plain left click has to cancel recording; it stays KWin's default.

## Watch out
The effect unbinds itself while a shortcut is being recorded, because a registered pointer shortcut swallows the click even in the settings window. The settings window asks the window daemon to do that, because a test fails if it calls the system itself.
To test without risking the live session, run a headless nested KWin on a private bus and runtime dir and send input through KWin's EIS D-Bus interface with libei, because a crash there costs nothing.
A saved keyboard list for an action also drops its default mouse button, because the saved list replaces the whole default.
In the code: kwin/mouse, crates/kvarts-wmd/src/keys.rs (mouse_lines, mouse_pause), settings/75-shortcuts.toml.
KWin can do only some actions on a title bar, so recording refuses the others with a note. A trigger nobody holds is written as Nothing, because deleting the key brings KWin's default back and removing a chip would do nothing.
In the code: crates/kvarts-keys/src/names.rs (title_binding), crates/kvarts-wmd/src/keys.rs (title_apply).
A rebuilt effect is not picked up by a running KWin, because the plugin loader keeps the old library mapped. So the daemon moves keys only to a twin that exists, otherwise they would be bound to nothing until the next login.
In the nested KWin test, free KWin's default key first or setting it on a twin does nothing, because the original still holds it.
In the code: kwin/mouse/kvarts-mouse.cpp (addPointerAction), crates/kvarts-wmd/src/keys.rs (under_pointer).
- A key code without a name must survive a round trip through the settings, or editing a row silently drops that key.
- A stored choice for an action that no longer exists is skipped, so test with an action the window manager really has.

In the code: `add_system_sections` in crates/kvarts-settings/src/shortcuts.rs, `system_wanted` in crates/kvarts-wmd/src/keys.rs, store keys `keys.sys.<component>.<action>` with dots escaped (`kvarts_keys::system_key`), `parse` accepts `#hex`.
