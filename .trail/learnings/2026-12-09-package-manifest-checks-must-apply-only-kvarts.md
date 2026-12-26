---
title: "Package manifest checks must apply only to Kvarts' own package kinds, not icons or other themes"
author: Kvarts
date: 2026-12-09
branch: architecture
cost: { minutes: 88, tokens: 1315650 }
id: l-a7b90f5d
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-config/src/lib.rs
  - crates/kvarts-config/src/manifest.rs
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-config/src/source.rs
  - docs/ARCHITECTURE.md
  - docs/CUSTOMIZING.md
  - packages/README.md
  - packages/animations/fade/kvarts.toml
  - packages/animations/flip/kvarts.toml
  - packages/animations/grow/kvarts.toml
---

## Watch out
- The generic branch of package install also handles icon, cursor, sound, GTK and Kvantum themes. A manifest check placed there without a kind guard refused every icon theme ("bad package id"), because those folders have no kvarts.toml.
- The Kvarts API version is written twice: in the Rust manifest module and in the window-frame shell script. Raise both together.

In the code: crates/kvarts-config/src/packages.rs install() guards the check with SHELL_KINDS.contains(&kind); API / MIN_API in crates/kvarts-config/src/manifest.rs; API_MAX in scripts/kvarts-wmdeco.
- On a host where Kvarts is not installed the nested shell loads no panel, because there are no built-in packages. Point XDG_DATA_HOME at a temp folder whose kvarts/builtin links to the repo's packages.
- The shell's stderr is lost, because the dev script pipes it and kills the pipes at exit; read the shell's own log instead.
- Qt.createComponent reaching Ready is not enough, because it only proves imports resolve: a renamed singleton used inside a binding fails only at runtime. Run the nested session too.

In the code: S=<temp>; mkdir -p $S/data/kvarts; ln -s $PWD/packages $S/data/kvarts/builtin; hook.sh = `sleep 3; spectacle -b -n -f -o $S/shot.png` (launcher: `quickshell -p shell/kvarts ipc call ui launcher`; notification: `notify-send A B`); run `XDG_DATA_HOME=$S/data KVARTS_DEV_HOOK=$S/hook.sh scripts/kvarts-dev virtual`. Log: `quickshell log $(ls -td /run/user/$UID/quickshell/by-id/*/ | head -1)/log.qslog`.
- configd runs every setting's apply command at start, and they include system tools (wpctl volume and mute, bluetoothctl power, nmcli radio), not only Kvarts scripts. Running configd or the nested dev session on the host therefore changed the host's volume, microphone, Bluetooth and Wi-Fi, because apply also ran for plain defaults. Fixed twice over: at start only values the user or the global theme set are applied, and the dev script sets KVARTS_NO_APPLY=1 so nothing is run at all. Never start configd on the host without it.
- Screen names differ between environments, because each compositor names its outputs: the nested dev KWin calls its screen Virtual-0, the VM Virtual-1, real hardware DP-1 etc. Per-monitor tests must ask the compositor (kscreen-doctor -o) instead of guessing.

In the code: crates/kvarts-config/src/apply.rs (disabled(), run_all with `stored`), crates/kvarts-configd/src/main.rs, scripts/kvarts-dev (export KVARTS_NO_APPLY=1).
- Aurorae is no longer inside the KWin repo but in its own (KDE/aurorae, v1/ and v2/), so KWin source searches miss it.
- The qml tool on the offscreen platform cannot grab items with QT_QUICK_BACKEND=software (grabToImage never calls back, the tool hangs); the default backend works.
- Qt sends log output to the journal when stderr is not a terminal, so a renderer looks silent; set QT_FORCE_STDERR_LOGGING=1.
- A 9-slice frame needs edges that look the same along their length; a gradient across the title bar survives, a picture in its middle does not.

In the code: crates/kvarts-deco (generator), shell/deco/render.qml + stub/org/kde/kwin/decoration, scripts/kvarts-wmdeco (library org.kde.kwin.aurorae.v2, theme __aurorae__svg__kvarts-deco-a|b).
- The plugin is built with g++ and moc directly (kwin/frame/build.sh), because CMake is not installed on the dev machine or the VM. It installs to ~/.local/lib/kvarts/plugins and KWin finds it through QT_PLUGIN_PATH set in kvarts-kwin.service. Replace the .so by renaming, never overwrite it: a running KWin has it mapped.
- Restarting kvarts-kwin alone inside a running session leaves a black screen (KWin comes back nested because WAYLAND_DISPLAY is set). Reboot the VM, or restart the whole login, to load a new plugin.
- Pointer tests in the VM through QMP are unreliable while the user's mouse is over the VM window: the host pointer keeps overriding the injected position.

In the code: kwin/frame/kvarts-frame.cpp, crates/kvarts-deco (writes kvarts.json + PNGs), scripts/kvarts-wmdeco (picks the plugin when its .so exists), settings/66-windows.toml wm.resize_grab.
- Catalog references are file names without line numbers, so ru.po does not change every time code moves.
- kvarts-i18n skips examples in comments; a line starting with `*` is code (a dereference) unless it is `* ` — a broader check silently dropped strings and marked their translations obsolete.
- A test fails when a string has no Russian translation: run `cargo run -p kvarts-i18n -- update` and translate the new entries in i18n/ru.po.

In the code: crates/kvarts-config/src/i18n.rs, crates/kvarts-i18n, shell/qml/Kvarts/I18n.qml, i18n/ru.po, docs/LOCALIZATION.md.
- KWin's calibrationMatrix property is a 4×4 matrix written row by row, but it uses the top-left 3×3 as libinput's affine matrix: the translation goes in the third column (elements 2 and 6), not the fourth. Putting it in the fourth was silently ignored.
- In QEMU the active absolute device can be the VMware VMMouse (event5), not the USB tablet.
- busctl takes an argument starting with "-1" for an option: pass `--` before the arguments.
- The device manager interface is org.kde.KWin.InputDeviceManager (property devicesSysNames).

In the code: crates/kvarts-config/src/input.rs, crates/kvarts-configd/src/main.rs (screens_stamp, map_pointers).
- A wallpaper `Image` with `anchors.fill` ignores `x`: put the slide offset on a plain Item around it.
- Screenshots from the VM are useless while the user is clicking in its window; stop injecting input when the picture changes by itself.

In the code: scripts/kvarts-kwinfx, session/systemd/kvarts-kwin.service, packages/panels/kvarts/Main.qml (reserve), crates/kvarts-wmd/src/main.rs, shell/kvarts/modules/Wallpaper.qml.

## Decided
- Shell/QML changes are checked on the host in a nested, invisible KWin started by the dev script, because it runs every Kvarts daemon on its own D-Bus and never touches the user's real desktop. A hook script drives it (opens the launcher over IPC, sends a notification) and takes screenshots with spectacle. The VM stays the test for session/startup changes, because only a clean system shows hidden Plasma dependencies.
- The Kvarts API is a real QML module on QML_IMPORT_PATH because an experiment showed Quickshell singletons work there: one instance per process, shared by the shell and by packages loaded at runtime.
- Frame packages stay QML for authors, but are rendered once offscreen into an Aurorae SVG theme that KWin paints with Aurorae v2, because KWin's QML engine (Aurorae v1) re-renders on a 10 ms timer that each size change restarts and meanwhile draws the old picture scaled to the new size: frames visibly "scaled" during a fast resize.
- Frame packages are painted by our own KDecoration3 plugin (org.kvarts.decoration), not Aurorae, because the user found thin or missing frames almost impossible to grab for resizing. Aurorae adds the invisible resize area only when side borders are switched off (BorderSize None/NoSides), which would hide every style's visible sides, and the "no frame" KWin rule removes the decoration and with it any resize area.
- "No frame" is now a zero-size frame of the plugin (kvarts.json with bare=true), so such windows still resize from their edges; the KWin no-border rule is only the fallback when the plugin is missing.
- The user rejected languages hardcoded in code and manifests ({ en, ru } tables, Config.tr(ru, en), if lang == "ru"). Text is now English at the place of use, and every language, Russian included, is an i18n/<lang>.po gettext catalog, because PO is the Linux standard that Poedit, Lokalize and Weblate edit, and a new language is just a file.
- Lookup order: the user's ~/.local/share/kvarts/i18n, then Kvarts' own catalogs, then packages' i18n/ folders; pt_BR falls back to pt, then English.
- Same English with two meanings gets a context (msgctxt; in TOML { text, context }), e.g. "Connect" as a heading vs a button, "Close" as a window button vs a mouse action.
- The shell gets a merged catalog file written by kvarts-configd and switches language live. The plural rule is sent as a table for 0..199 (every rule depends only on n < 200 or n % 100), so the rules exist only once, in Rust.
- The user found the mouse wrong on a rotated monitor in the VM. KWin maps absolute pointers (QEMU tablet, VMware VMMouse, remote consoles) straight onto the rotated desktop, while the host shows the unrotated picture, so the cursor ran sideways. kvarts-configd now sets each absolute pointer's calibration matrix to the inverse of the screen rotation, at start and whenever KWin rewrites its output config file; Settings does it right after Displays → Apply.
- Only with a single enabled screen; with several, one matrix cannot undo one screen's rotation, so it is reset. Touchscreens and tablets are skipped: KWin rotates them itself.
- Window open/close/minimise animations did nothing in the VM. Two causes, both fixed: (1) at login configd runs kvarts-kwinfx while KWin is still starting; the script wrote `scaleEnabled=true` and tried to load the effect over D-Bus, the call failed, and its `a && on || off` shell chain then fell into `off` and wrote `false` for the very effect it had just chosen. It now writes kwinrc first, waits until KWin answers, and only then loads/unloads effects. (2) On software rendering (llvmpipe: VMs, fallback GPUs) KWin reports every animated effect as unsupported; `KWIN_EFFECTS_FORCE_ANIMATIONS=1` in kvarts-kwin.service keeps them, whether to animate is the user's choice in Settings → Animations.
- The dock's exclusive zone must not depend on whether a window touches the bar. It did (a lowered bar reserved less), so a maximised window changed the work area, lost the touch, and the area flipped back: the window jittered and never settled against the bar. A "lower" dock now always reserves its thickness only.
- kvarts-wmd waits for KWin to own org.kde.KWin on the bus before the first call. Calling early gave ServiceUnknown and then the connection sat on replies for 28 s, so the taskbar's window list was late at every login.
- configd and wmd start After kvarts-wayland-ready.service: kscreen-doctor without WAYLAND_DISPLAY aborts and left a core dump at each login.

## Tried and ruled out
- Tuning the QML decoration: there is no option, the delay and the scaled drawImage are in Aurorae's code.
- Two kwriteconfig6 processes racing on kwinrc: tried to reproduce it, five parallel runs never lost a key. It was the script's own `||` fallback.
