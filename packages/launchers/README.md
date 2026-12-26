# Launcher packages

`Main.qml`, a window that shows while `Shell.isOpen("launcher")` (Meta+Space, the menu button).
Call `Shell.close("launcher")` to close. Apps: `DesktopEntries.applications.values` (Quickshell),
`Apps.run(entry)`.
`Search.query(text, filter, limit)` gives ready results (`Search.hits`, `Search.answer`): apps, files, settings
pages, actions, sums and currencies, forgiving the case, the keyboard layout and typos (`Search.qml`).
`Session` sleeps, restarts, shuts down, now or on a timer. Use `Fx { event: "launcher" }` for the open/close animation and bind the window's
`visible` to `Shell.isOpen("launcher") || fx.active`, as `kvarts/Main.qml` does.
A window that covers the screen belongs on `WlrLayer.Top` while it is open, with `ExclusionMode.Normal`: on `Overlay`
it lies over the panel's menus and window previews, which then cannot be clicked.

## Permissions

Declare what the package uses in `kvarts.toml`, e.g. `permissions = ["session", "files.home"]` (the names are in
docs/ARCHITECTURE.md §6). Settings shows the list at install, and the services refuse the rest: without
the permission the call does nothing and the data does not arrive.
