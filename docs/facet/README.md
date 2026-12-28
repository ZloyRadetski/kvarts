# Facet, the visual language of Kvarts

Read this folder before you draw or restyle anything that a person sees: a widget, a menu, a window, a page.

The look is called **Facet** (in Russian «Грань»), after the flat face of a crystal: Kvarts means quartz, and the cut corner
is its mark. It looks like a sheet of a technical drawing: near-black paper, hairlines, corners cut at 45 degrees, numbers and
rulers, one large heavy title. White is kept for what is switched on and for the one main action.

| Read | When |
|---|---|
| [look.md](look.md) | always, first: the whole look on one page, with its numbers |
| [design.md](design.md) | the reasons, the words for the parts, what to do and not to do |
| [behavior.md](behavior.md) | always: how things act, after Apple's guidelines; asking, undo, feedback, access |
| [components.md](components.md) | which ready part to take, and its properties |
| [layout.md](layout.md) | composing a window, a page, a menu or a widget |
| [motion.md](motion.md) | anything moves |
| [copy.md](copy.md) | anything has words |
| [liquid-glass.md](liquid-glass.md) | you work on the rice Liquid Glass: what differs from Facet there |
| [tone.md](tone.md) | you work on the rice Tone (a plan, in Russian; a first trial is in `rices/tone`) |
| [checklist.md](checklist.md) | before you call the work done |

**Which document wins.** The code of the tokens (`shell/qml/Kvarts/Theme.qml`, `crates/kvarts-ui/ui/kit.slint`), then
`docs/STYLE.md` (the decisions, in Russian), then this folder. The look is Facet and the behaviour from Apple's
guidelines; where the look gets in the way of reading, understanding or pressing, the look gives way. If they disagree, tell the user and correct the document.

## Use the library, do not redraw it

The look is a shared library in two implementations with the same names and numbers.

### QML: widgets, panels, menus, any Quickshell program

```qml
import Quickshell
import QtQuick
import Kvarts
import Kvarts.Controls

FloatingWindow {
    id: win
    implicitWidth: 420; implicitHeight: 260
    property bool dnd: true
    property string mode: "balanced"
    Rectangle {
        anchors.fill: parent
        color: Theme.sheet
        Column {
            anchors { fill: parent; margins: Theme.s4 }
            spacing: Theme.s3
            SectionHead { width: parent.width; title: "Sound"; note: "01 / 02" }
            SwitchRow { width: parent.width; text: "Do not disturb"; checked: win.dnd; onToggled: on => win.dnd = on }
            Segmented {
                width: parent.width
                options: [{ id: "quiet", text: "Quiet" }, { id: "balanced", text: "Balanced" }]
                current: win.mode
                onPicked: id => win.mode = id
            }
            TextButton { text: "Apply"; on: true; onClicked: console.log("apply") }
        }
    }
}
```

- A package of Kvarts (`packages/…`) finds the modules by itself.
- A separate program needs `QML_IMPORT_PATH=~/.local/share/kvarts/qml` (from the source tree: `shell/qml`) and must run
  in **Quickshell**: `quickshell -p shell.qml`. Plain `qml6` or a C++ Qt program cannot load the modules, because
  `Theme` and `Config` use Quickshell.
- The program follows the user's theme, corner shape, fonts and animation speed without code of its own.

### Slint: windows written in Rust

Depend on the crate `kvarts-ui`, import `crates/kvarts-ui/ui/kit.slint` by path, and call `apply_look!` at the start and
whenever the theme or the animation settings change. `kvarts-taskmgr` is the small example, `kvarts-settings` the large one.

### Everything else

Plain Qt programs get the look from `qt/style`, GTK programs from generated CSS. GTK cannot cut a corner, so there the
corners are almost square (2 px). The outer corners of all windows are cut by `kwin/corners`.

### See the parts

```sh
QML_IMPORT_PATH=$PWD/shell/qml scripts/kvarts-sandbox quickshell -p shell/showcase/shell.qml
```

`KVARTS_SHOWCASE_PAGE=buttons|rows|shapes|menus|fonts` opens a page of it.

## A part is missing?

Do not build it silently inside one widget. Tell the user, and if it could be of use elsewhere, propose its API for
`Kvarts.Controls` (and for `kit.slint` when a Slint window needs it). This is a rule of the project (`CLAUDE.md`).

## Where this comes from

[behavior.md](behavior.md) names its own source. The rest:

Adapted from the Lithic documentation of Ryoku, `docs/lithic/` in <https://github.com/Ryoku-dev/ryoku> at commit
`5c8db9c22cb6a3920333ccfc7fdd27ff5e5582f7`, licensed GPL-3.0; Kvarts is GPL-3.0-or-later. **Changed for Kvarts on
2026-12-25**: rewritten shorter; numbers, colours, fonts and names of parts are ours; everything about Japanese writing,
the Ryoku brand, trading cards and badges, its three other design styles and its own library is left out.
