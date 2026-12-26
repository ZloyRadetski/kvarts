# Shortcut sheet packages

Packages in this folder fill the `shortcuts` slot (`slot = "shortcuts"` in `kvarts.toml`, entry `Main.qml`): the sheet
that opens with Super+. (`kvarts/shortcuts`) or `kvarts-ctl popup shortcuts toggle`.

Open/close state is `Shell.isOpen("shortcuts")` / `Shell.close("shortcuts")`; the slot runs in the shared `aux` process.
The list comes from `Shortcuts` (requires `permissions = ["shortcuts.read"]`): call `Shortcuts.refresh()` on opening and
draw `Shortcuts.groups`. `KeyCaps { keys: "Meta+Shift+S" }` of `Kvarts.Controls` draws one shortcut as keys.
