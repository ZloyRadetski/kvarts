---
title: The Settings window can be screenshotted in the hidden nested session
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 16, tokens: 196682 }
id: l-5468a597
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/schema.rs
  - crates/kvarts-settings/src/main.rs
  - crates/kvarts-settings/ui/app.slint
  - docs/APPLETS.md
  - i18n/ru.po
  - i18n/template.pot
  - packages/panels/kvarts/i18n/ru.po
  - packages/panels/kvarts/i18n/template.pot
  - packages/panels/kvarts/settings.toml
  - packages/panels/kvarts/Main.qml
---

## Decided
To check how a Settings page looks, run the hidden session with KWin's screenshot permission check switched off, because otherwise the screenshot tool is not allowed to capture; the dev hook opens the page and captures the whole screen.
Super + wheel on a taskbar icon changes that program's volume. It works only while the window manager binds nothing to Super + wheel, because KWin consumes the wheel over any window, panels included.
Screen brightness goes through one worker that reads the value back after writing, so a monitor that refuses leaves the slider on the real value.

## Tried and ruled out
Only making the hidden screen taller does not work, because the window stays at its preferred height and the page does not scroll by script. To see the lower sections, raise the screen height (in a temporary copy of the dev script) and also the window's preferred and minimum height, rebuild Settings, then put the height back before committing.

In the code: `KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KVARTS_DEV_HOOK=hook.sh scripts/kvarts-dev virtual`; hook runs `kvarts-settings dock &`, `sleep 5`, `spectacle -b -n -f -o shot.png`. Window height is in `crates/kvarts-settings/ui/app.slint` (`preferred-height: 820px`).
Handling it in the panel alone did not work: with the machine's old "maximize/restore" binding the panel never saw a wheel event with Super held. Ctrl + wheel arrives regardless, so it is not proof that Super works.
Writing without verification looked like it worked while one of this desktop's monitors silently ignored it. Changing a setting in the hidden session did not change anything, because that session only logs apply commands.

## Watch out
Assigning any action to "Modifier + wheel" in Settings turns the taskbar scroll off. Console debug lines from the panel are lost through the dev script's pipe; read them with `quickshell log`.
In the code: kwinrc [MouseBindings] CommandAllWheel=Nothing; scripts/kvarts-wmmouse; packages/panels/kvarts/Main.qml; Audio.changeAppVolume.
Brightness in the hidden session is the real monitors: note the values and restore them. To test an apply script there, call it directly with its own XDG_CONFIG_HOME. The hidden session keeps its notification history and do-not-disturb between runs. For the fake pointer a wheel notch is 15, not 1.
In the code: `crates/kvarts-wmd/src/brightness.rs`, `scripts/kvarts-dev` (KVARTS_NO_APPLY), `scripts/kvarts-nightlight`.
