---
title: The taskbar came up without windows for 35 seconds at login because the window service blocked its own bus connection
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 33, tokens: 961094 }
id: l-eabf0c34
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-wmd/src/main.rs
  - shell/qml/Kvarts/Config.qml
  - shell/qml/Kvarts/Apps.qml
  - packages/launchers/kvarts/Main.qml
  - crates/kvarts-config/src/schema.rs
  - slots.toml
  - Cargo.lock
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-config/src/slots.rs
  - crates/kvarts-config/src/source.rs
---

## Decided
- The window service listened to every name change on the session bus but read none of them until KWin's script was loaded. zbus stops reading the socket when one stream's queue (64) is full, so the crowd of programs at login blocked the connection and KWin's replies were never seen. Subscribe with a filter (only KWin's name), so the queue cannot fill. Earlier this was put down to KWin being slow or to calling it too early.
- The panel, launcher and notifications are built only after the first settings snapshot (or 3 s without one), so they do not appear with default looks and then jump.
- Desktop entries are looked up through one reactive function, because the lookup is a plain call and the files are scanned in the background: a binding that asked too early kept the blank icon for good.
- KDE apps get a small overlay icon theme over the chosen one when it mixes PNG and SVG (Adwaita). KIconThemes takes any .png before an .svg, so it enlarged 16 px pictures, and filled gaps from light Breeze, invisible on dark windows. The user's choice of theme stays as it is; GTK gets the original.
- Packages may not touch the system, so a new search service does apps, files, settings pages, actions, sums and currencies; the launcher only draws. This also makes matching testable.
- Matching tries the text as typed, on the other keyboard layout and transliterated, then typos. Currency names are a data file, not code.
- Rates are the whole table from a free source without a key, cached, so what the user types never leaves the machine.
- The button does what the user's own host menu does: pkexec eac-setup boot, after a confirmation, because the reboot closes everything. eac-status only checks readiness.
- Right arrow and Enter both open submenus; Left at the left edge goes back.
- Animation keys stay shared (anim.<event>, _ms, _curve) because global themes and saved profiles set them; only the place that declares them moved into the package that plays them. Which events a slot may offer is listed with the slot.
- A manifest decides what is conditional (when) and what folds (collapsed); the Settings window has no per-page code.
- A package without these sections offers no animation settings, even if it plays one with the defaults.
- Package strings live in the package's own catalogs; one update run at the repository root covers them all.
- Shell texts switch live. Application names and the language of newly started programs are fixed per process, so a real language change restarts the panel and launcher slots, resetting their start limit first so repeated switching is not taken for a crash loop.
- Slot services end only the shell process on stop.
- The settings daemon writes what each slot's packages declared; services look the client up by process and cgroup and limit only the shell process of a slot. Settings, the control tool and programs started from the panel stay unlimited, although they can sit in the same cgroup.
- Audio, media and battery permissions are shown but not enforced: those objects live inside the shell process, not in a service. Running programs and internet access cannot be checked at all.
- Proxy events stay open to every slot because the shell passes the proxy environment to programs it starts.
- A package with permissions installs only after the person agrees.
- Without Plasma nothing handled the volume and player keys; the window script (kwin/scripts/kvarts-wm/contents/code/main.js) registers them and the shell's indicator object (shell/qml/Kvarts/Osd.qml) acts on them, so they work with any indicator package, even a broken one.
- A package only draws, so it needs no permissions.

## Watch out
- Any zbus signal stream that is created early and read late can wedge the whole connection.
- The hang does not show by restarting the service alone: KWin must be busy while bus clients come and go.
- Icon and colour changes run side by side; both touch the icon theme, so they take a lock.

In the code: crates/kvarts-wmd/src/main.rs (receive_name_owner_changed_with_args), shell/qml/Kvarts/Config.qml (ready), shell/qml/Kvarts/Apps.qml (entry), scripts/kvarts-look (icons_kde, kvarts-overlay-*). Reproduce: in the VM stop kvarts-wmd, kill -STOP kwin_wayland for 4 s, start kvarts-wmd, meanwhile loop `busctl --user list`; old build 35 s, fixed 4 s.
- At login the settings daemon may write the translation catalog after the search service starts, so Russian queries found nothing; the index is rebuilt when the catalog changes.
- Keys injected into the VM go to whatever has focus: check a screenshot before pressing Enter, and stop when the user is using the VM.

In the code: crates/kvarts-searchd (matching.rs, currencies.toml), shell/qml/Kvarts/Search.qml, packages/launchers/kvarts/Main.qml.
- eac-setup exists only on CachyOS, so in the test VM the button can only report that it is missing. The real reboot is untested.

In the code: crates/kvarts-sessiond (Fortnite), packages/launchers/kvarts/Main.qml (opensPage, move).
- A "when" naming a missing key hides the block forever; a test checks the shipped manifests only.
- Columns: 2 means full width above both columns, not below them.

In the code: crates/kvarts-config/src/schema.rs (When, add_package), slots.toml (animations).
- Programs started from the panel or launcher live inside that slot's cgroup. With the default stop mode a slot restart (deploy, package change, crash) silently closed the user's open programs.
- Item shaders cannot be checked with the offscreen Qt platform; render them inside a throwaway virtual KWin.

In the code: session/systemd/kvarts-slot@.service (KillMode), scripts/kvarts-locale, crates/kvarts-i18n (trees), packages/animations/ink.
- A built-in package that starts using a new part of the API must declare it or the data silently stops arriving; a test covers the known calls.
- Third-party packages without a permissions line lose window, session and notification access.

In the code: crates/kvarts-ipc/src/grants.rs, serve_guarded, crates/kvarts-config/src/grants.rs, manifest.rs (builtin_packages_declare_what_they_use).
- QML singletons are created on first use and load their data later. Anything that writes a text once (not a binding) must create the translator and the player list at start, or the first message comes out in English or empty.
- The test VM has no sound card: create a temporary null sink to try volume.
