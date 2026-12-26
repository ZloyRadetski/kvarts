# Recording overlay packages

Packages in this folder fill the `recorder` slot (`slot = "recorder"` in `kvarts.toml`, entry `Main.qml`): the overlay
that opens over a game with Super+Alt+R (`kvarts/recorder`) or `kvarts-ctl popup recorder toggle`.

Open/close state is `Shell.isOpen("recorder")` / `Shell.close("recorder")`; the slot runs in the shared `aux` process.
The state and the actions come from `Capture` (requires `permissions = ["recording"]`), the settings are the
`record.*` keys through `Config`, the same ones as on the Recording page of the Settings app.
