# Snap preview packages

Packages in this folder fill the `snap` slot (`slot = "snap"` in `kvarts.toml`, entry `Main.qml`).

They are staged into `~/.local/share/kvarts/snap/Main.qml` by `kvarts-snap` and loaded directly by KWin (`kwinrc [Outline] QmlPath`). They must use **pure `QtQuick`** (and optionally `org.kde.kirigami` for `Kirigami.Theme.highlightColor` / `Kirigami.Units`), with no `Quickshell` or `org.kde.plasma.*` imports.

## KWin `outline` context object

- `outline.active` — `bool`, whether a snap preview is currently shown
- `outline.geometry` — `rect`, target snap zone in screen coordinates
- `outline.unifiedGeometry` — `rect`, bounding box across screens
- `outline.visualParentGeometry` — `rect`, geometry of the window being dragged
