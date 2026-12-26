# Indicator packages (slot `osd`)

The indicator for volume, the microphone, keyboard layout, the player and the snow switch. A package is a `Main.qml` with its own window that
draws what `Osd` (`import Kvarts 1.0`) says and hides itself again; `kvarts/` is the example. `Osd.serial`
goes up each time there is something to show; `kind`, `icon`, `text` and `value` (0..1, or -1 for no bar)
describe it; `output` is the screen the pointer is on, where the shell puts the window. When to show and the multimedia keys are the platform's, so a package needs no permissions.
`Fx { event: "osd" }` plays the chosen animation.
