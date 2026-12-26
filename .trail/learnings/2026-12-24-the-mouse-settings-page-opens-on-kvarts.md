---
title: "The Mouse settings page opens on the mouse in the user's hand, because a keyboard can call itself a mouse"
author: Kvarts
date: 2026-12-24
branch: architecture
cost: { minutes: 181, tokens: 1996582 }
id: l-e8a13ba8
scope: repo
status: active
src: agent
touches:
  - i18n/ru.po
  - i18n/template.pot
  - packages/osd/README.md
  - settings/75-shortcuts.toml
  - shell/qml/Kvarts/Osd.qml
  - kwin/mouse/kvarts-mouse.cpp
  - crates/kvarts-config/src/mice.rs
  - crates/kvarts-netd/src/targets.rs
  - crates/kvarts-config/src/store.rs
  - crates/kvarts-filed/src/main.rs
---

## Decided
The Mouse page opens on the mouse the user clicked with last. The settings themselves always worked: the page silently opened on the first device by name, and that was a gaming keyboard that also calls itself a mouse, so natural scrolling was switched for a device nobody scrolls with.

In the code: kwin/mouse/kvarts-mouse.cpp writes $XDG_RUNTIME_DIR/kvarts/mouse-used on a button press; crates/kvarts-config/src/mice.rs puts that device first.
- Our KWin effects say explicitly that they do not block direct scanout: the default answer is that they do, even when they draw nothing.
- A file that cannot be read is not an empty file. Only "not found" counts as empty; anything else stops the write, so the user's settings are never replaced with a blank.
- Newer file listings and thumbnail batches cancel only older ones of the same list, not those of another window or tab.
- Handing a screenshot to the editor needs an answer; without an editor the sender saves the picture itself.
- Media position is counted once for everyone who shows it, and only while something showing it is visible.
- Watching a file that a slider writes needs a pause before the copy and no start limit, or the watcher dies until the next login.
The snow is an effect without paint hooks. Flakes are a child item of the wallpaper window, a pile is a child of the window it lies on, falling crumbs sit in the overlay. So stacking, animations and hiding from screen sharing come by themselves and only what moves is repainted. The weather package is data only (pictures and numbers); the engine is one.
Windows hidden from screen sharing are ignored by flakes and drop no crumbs: otherwise the recording would show their outline. Their snow grows by itself.
The panel tells where its visible bar is (a shared element), because its window and its clickable area are larger than the bar.
The table of flake layers never holds an empty entry: a layer is added only when it is created. A KWin effect runs inside the compositor, so one null pointer takes the whole session's windows down.
The place to draw again is marked in cells of 128 px and joined into a few wide rectangles. With one rectangle per flake KWin took 32-40 % of a core in the hidden session with two 2560x1440 outputs, now 3-4 %; on the user's machine it was a whole core and about 15 frames a second. Piles are drawn in tiles of 256 px, only the changed ones are uploaded.
The bank the pointer pushes up has a height limit, and pushes are merged to steps of 7 ms, so a 1000 Hz mouse throws the snow no further than a 125 Hz one.
The pointer alone does nothing to the snow. The user first asked for snow that reacts to the pointer, tried it, and then had all of it removed: snow is taken with the left button held, rolled into balls, and the balls are carried, thrown and stacked. Balls must come out in different sizes, so a ball grows slowly with the distance it rolls.
- The user found that balls could not be moved to another window and that snowmen were indestructible. A ball let go in front of a window now stands on its top edge even while the hand still moves, unless it is thrown upwards. Thrown balls, a hard swing and a long fall break balls and snowmen.
- The user wants uneven balls without any pattern on them, and many different snowmen. The head decides the outfit, so it keeps its hat when it is moved.
Balls may be made on windows hidden from screen recording. While such a window is visible, everything of the snow that moves near it (held and falling balls, crumbs) is a part of that window in the scene, so the window manager leaves it out of recordings together with the window. The user set the condition: no risk to security, drop the feature if it cannot be proved.
A taskbar that glides tells the effect at the start where it goes and for how long; the snow is moved by the same curve. The user insisted that snow stays on the dynamic taskbar.

In the code: Ball::veil, Crumb::veil, World::cloak in kwin/snow; `rest` and `ms` of BarShape.
While a window hidden from screen sharing is moved or resized, and for 1.5 s after, no snow outside its outline is a part of it. Snow shaken off it vanishes instead of falling. Falling snow near a still hidden window is kept, in a layer only as large as the snow in it.

In the code: `unsteady()`, `bare()`, `spill()` and `showLumps()` in `kwin/snow/kvarts-snow.cpp`.

## Tried and ruled out
Hiding keyboards from the list: mouse receivers report keyboards in the same device group, so the two cannot be told apart.
- Gliding a progress line between seconds: a creeping animation redraws its window at the full frame rate.
- A deferred start for the platform theme when qt6ct is missing: it could fire on a deleted object. The theme is simply not created.
- Taking the bar from the clickable area: with icon magnification the area is taller than the bar and the snow hung in the air.
- Asking KWin for the panel's namespace through its public class: the class is not exported and the effect does not link. An explicit template instantiation reaches the member and fails to compile, not at run time, should it go away.
The reboot the user reported was not caused by the snow: the log shows an ordinary reboot asked for from the session. The crash was a separate event, found through the coredump list.
Blaming the redraw of the piles: drawing them in tiles alone changed nothing measurable. The profile showed 90 % of the time in joining regions.
- Flakes pushed aside and piles dug by the moving pointer: flakes shot away, piles turned into spikes; even after both were fixed the user did not want it.
- A small upper limit for the ball (about 40 px) with fast growth: every ball reached it after a short roll and all looked the same.
- Putting the middle of a taken ball under the pointer: a big ball jumps. It keeps the place where it was taken.
- Letting a released ball simply fall: its middle is usually already below the edge, so it is never caught and falls past the window.
- Letting a held ball hit others from 420 px/s: a hand brings a ball at 500 and more, so it broke before a snowman could be built.
Drawing moving snow over all windows: that layer is always recorded and shows the edge of the hidden window. Writing the bar shape after the animation: the snow jumps at the end.
- One layer for the falling snow, as large as all screens, attached to the hidden window. With wobbly windows on, the window hardly followed the pointer and the snow stood still in the air. Such effects draw the window with everything attached to it as one picture and seldom renew it.
- Putting that snow on the common layer over the windows: recordings show that layer.

## Watch out
One mouse is a different device by cable and through its receiver; each keeps its own settings.
A running window manager keeps the old effect until the next login.
- While a new entry is being renamed the listing is held only if that entry is already in the list, or the rename would hang.
- Effects built into KWin change only after the next login.
- Not covered by this check: screenshot editor window, file window, pickers, looks windows, classic and topbar panels, launchpad, poster, window frame renderer.

In the code: kwin/{mouse,veil,corners} (blocksDirectScanout), crates/kvarts-netd/src/targets.rs (Ini::ready), crates/kvarts-config/src/store.rs (read_table), crates/kvarts-filed/src/main.rs (Newest), crates/kvarts-proto (ShellEvent::ShotTaken), shell/qml/Kvarts/Controls/MediaWatch.qml, session/systemd/kvarts-greeter-screens.service, qt/platformtheme/kvarts-theme.cpp, shell/kvarts/modules/FileBrowserModel.qml.
- An effect already loaded stays mapped: a rebuilt one works only after the next login.
- A hidden test session loads packages only from ~/.local/share/kvarts or /usr/share; from elsewhere it silently falls back to another panel. Give it its own HOME with a real copy of the packages, not a link.

In the code: kwin/snow/kvarts-snow.cpp, kwin/snow/snow-sim.h, kwin/snow/test.sh, shell/qml/Kvarts/BarShape.qml, crates/kvarts-wmd/src/snow.rs, packages/weather/kvarts; files snow.json and bars/<monitor>.json in KVARTS_RUNTIME_DIR.
- Before an effect is tried in the real session, stress it in the hidden one: change settings under a maximised window, in "only piles" mode, while switched off, and load and unload it in between. The first check only changed settings with flakes falling and missed this.
- A live test that is cut off leaves its settings switched on. Here the snow stayed on after the reboot and crashed KWin later.
- KWin keeps an effect that was loaded once until the next login, so a fixed build does not work before that.

In the code: `showFlakes` and `loadConfig` in `kwin/snow/kvarts-snow.cpp`; `operator[]` on `m_flakes` made the empty entry.
KWin joins repaint rectangles one by one, so the cost grows with the square of their number. This holds for any effect with many small moving things.
KWin keeps an effect's file loaded until the next login. Installing restarts the services, they reread the settings, and the old build in memory gets them: that is how an already fixed crash brought KWin down a second time.
perf is not there and KWin cannot be traced (it has a capability): a sampler with SIGPROF inside a scratch copy of the effect works.
In the code: SpriteItem::show and PileItem::draw in kwin/snow/kvarts-snow.cpp, World::pointer and Pile::dig in kwin/snow/snow-sim.h.
- KWin keeps the old build of an effect in memory until the next login. Installing restarts the services, which load that old build again a few seconds later; check a while after the install, not at once.
- A press on snow is swallowed even if no ball comes of it, because at that moment it is not known yet.

In the code: `kwin/snow/snow-balls.h` (`PACKED`, `biggest`, `m_offX`), `takeButton` in `kwin/snow/kvarts-snow.cpp`, checks in `kwin/snow/test.sh`.
- Raising or lowering the speed at which a held ball hits changes how easy it is to build a snowman; try both building and breaking with real input.
- In the code: `SWING`, `SMASH`, `TOPPLE`, `putOn()` in kwin/snow/snow-balls.h; outfits are the `DRESSES` table in kwin/snow/snowmen.h.
Check with screenshots that must be identical pixel by pixel, and take a control picture with the window shown, or an empty test passes. A hidden test session uses its own copy of the built-in packages: refresh it after changing a panel, or the old one is measured.
Total CPU did not measurably change with the lighter code: the snow itself is about 0.1 ms per frame, the rest is the window manager redrawing the screens; only fewer frames per second lower that.
- The leak check does not find this: it never moves the hidden window. Test move and resize with wobbly windows loaded.
- A hidden window is missing from screenshots. To see it, use a throwaway build that treats an ordinary window as hidden by its title.
