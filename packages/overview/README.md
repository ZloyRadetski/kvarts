# Window overview packages

Packages in this folder fill the `overview` slot (`slot = "overview"` in `kvarts.toml`, entry `Main.qml`).

The `overview` slot runs as its own popup process (`kvarts-slot@overview.service`, `popup = "overview"`). Open/close state is controlled via `Shell.isOpen("overview")` / `Shell.close("overview")` and toggled with `kvarts-ctl popup overview toggle` or the `kvarts/overview` shortcut.

Window data and live thumbnails come from `Windows.taskbar`, `Windows.requestThumbnails(ids)`, `Windows.thumbnails`, `Windows.activate(id)`, and `Windows.close(id)` (requires `permissions = ["windows.read", "windows.control"]`).
