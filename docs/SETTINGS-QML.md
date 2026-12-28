# Settings in QML: the trial (plan step 8.1)

**Recommendation: no go. Keep Settings in Slint.** The same page in QML starts slower when the system is warm and takes
about three times the memory, and it does this while drawing less than the Slint page.

The code of the trial is not in the main branch: it lies in the branch `trial-settings-qml`.

## What was built
- `shell/settings/shell.qml`: the window, the tree of pages, one page drawn from its manifest (shown: "Animations").
  Toggles, sliders, choices, text, numbers; a change is previewed, then saved or discarded, with a reset per setting.
  Action buttons are drawn but do nothing. Nothing starts this window.
- `kvarts-ctl settings page <id> --json` (`kvarts_config::view`): the page as data. QML reads no TOML.
- Two new shared controls: `SettingRow`, `PageHead`.

Try it: `QML_IMPORT_PATH=$PWD/shell/qml quickshell -p shell/settings/shell.qml`

## Numbers
2026-12-27, release binaries, hidden 1600x900 session, page "Animations" with animations on, 7 cold and 9 warm starts.
Other sessions were using the machine (load 8 to 15), so two whole runs were made; a cell gives both medians.
"First" is the first picture on the screen, "full" the last change. One screenshot takes 7 ms.

| | Slint Settings | QML, own process | QML inside a running process |
|---|---|---|---|
| warm, first, ms | 198 / 186 (144–552) | 476 / 481 (415–735) | 258 / 261 (221–368) |
| warm, full, ms | 377 / 369 (354–749) | 614 / 617 (545–883) | 400 / 438 (369–526) |
| cold, first, ms | 585 / 737 (530–912) | 583 / 725 (482–916) | first open: 352 / 314 |
| cold, full, ms | 767 / 901 (712–1044) | 738 / 863 (611–1081) | first open: 477 / 454 |
| memory while open (PSS), MiB | 65 / 53 (53–118) | 173 / 177 (127–182) | +113 / +109 |
| memory after closing, MiB | 0 | 0 | +90 / +86 stays |

- Cold: the home folder's cache is removed and our own files are dropped from the page cache. System libraries stay
  cached, so a real first start after boot is slower for both.
- "Inside a running process" is an estimate: a separate quickshell with one tiny surface and no window (84–89 MiB), the
  window opened over IPC. The shell's `aux` process (where the file manager lives) has other things loaded already.
- For comparison, the numbers of step 0.4 (page "Dock", animations off): first picture 252 ms median.
- To repeat: see the head of `tests/look/settings-measure.py` (about three minutes).

The Slint page also has search, the profile menu, "Reset page", the picture, the counters and the list of sections.
The trial has none of them, so the QML side of the table is, if anything, too kind.

## What all the other pages would still need
Field kinds in `settings/*.toml`, by number of fields:

- Done in the trial: toggle 87, choice 70, slider 64, text 21, number 5.
- Drawn, not working: action 16. The actions are code inside `kvarts-settings` and would have to move to a shared place.
- Missing: shortcut 66, packages 28, info 21, color 18, list 7, password 3, font 2, apps 2, gallery 1, displays 1,
  data 1, commands 1, and the kinds of package settings (binds, buttons, parts). Some have a control already
  (`ColorButton`, `FontButton`, `ListField`, `Field` with `echoMode`, `KeyCaps`); none is wired.
- Also missing: values the system keeps (`state =`), `live =`, the layouts `instrument` and `swatches`, the font and
  shape previews, settings per monitor, profiles, search, noticing that a rice or a manifest changed while open.

Special pages, lines in `ui/app.slint` (and the Rust behind them):

| Page or part | Slint lines | Rust |
|---|---|---|
| Wi-Fi and network | 310 | `net.rs` 600 |
| Bluetooth | 135 | in `main.rs` |
| Bar buttons | 165 | in `main.rs` |
| Packages and galleries | 130 | in `main.rs` |
| Displays | 130 | `displays.rs` 500 |
| Parts of a panel | 95 | in `main.rs` |
| Swatches, instrument, font and shape samples | 90 | in `main.rs` |
| Shortcuts, commands, binds | 45 | `shortcuts.rs` 355 |
| About | 40 | `about.rs` 195 |

In all, `ui/app.slint` is 2200 lines and `main.rs` 3400. Most of `main.rs` is logic that a QML window could only reach
through new `kvarts-ctl` commands or a daemon.

## When to look again
If Settings had to live in the shell for another reason: a window in a running process opens almost as fast as Slint
does. The price is about 90 MiB that is not given back after closing.
