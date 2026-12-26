# Session menu packages (slot `session-menu`)

Lock, sleep, log out, restart, shut down. A package is a `Main.qml` with its own window, visible while
`Shell.isOpen("session_menu")`; it closes itself with `Shell.close("session_menu")` and does the actions with `Session`
(`permissions = ["session"]`); `kvarts/` is the example. The menu opens with Ctrl+Alt+Delete,
`Shell.toggle("session_menu")` or `kvarts-ctl session-menu`. `Fx { event: "session" }` plays the chosen animation.
