# Notification packages

`Main.qml`, usually a `PanelWindow` on the overlay layer. kvarts-notifyd decides what is shown and
for how long; the package only draws `Notifications.list`:

`{id, app, summary, body, icon, image, urgency (0 low, 1 normal, 2 critical), actions: [{key, label}],
image_w, image_h, files: [path], kind}`

* `image` is a picture file of `image_w`×`image_h` when these are not 0, otherwise maybe an icon name;
  `Notifications.shape(n)` says how it is best drawn: `"banner"`, `"side"`, `"avatar"` or `""`. It may arrive a
  moment later: the same `id` then comes once more.
* `files` are local files it is about (hint `x-kde-urls`, any program can send it). `kind` is `"screenshot"`,
  `"screenshot-copy"` (only in the clipboard) or `"recording"` for our own ones, `""` for the rest.

`Notifications.dismiss(id)` closes one, `Notifications.invoke(id, key)` presses an action button,
`Notifications.open(n, true)` is the click on the card (the program, or the file in the file manager),
`Notifications.hold(id, on)` keeps it while the pointer is there, `Notifications.files(id, what)` does something with
its files and `Notifications.acts(n)` lists what is worth offering. Ready parts in `Kvarts.Controls`: `NotePicture`
(avatar or icon), `NoteActs` (the buttons), `FileArea` (click, pull the file out, swipe away). `NoteTime` draws
how long a popup stays as a line on the edge of its card. Use
`Fx { event: "notify" }` for the user's chosen in/out animation — `kvarts/` keeps leaving cards alive
until their out animation ends; `compact/` is the minimal version.

## Permissions

Declare what the package uses in `kvarts.toml`, e.g. `permissions = ["notifications.read"]` (the names are in
docs/ARCHITECTURE.md §6). Settings shows the list at install, and the services refuse the rest: without
the permission the call does nothing and the data does not arrive.
