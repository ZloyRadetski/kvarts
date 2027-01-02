# Kvarts extensions

An **extension** is an independent third-party package that adds new UI or behaviour alongside the built-in shell
(overlays over all windows, custom HUDs, background utilities with keyboard shortcuts), rather than replacing an
existing slot.

## Isolation and safety

Each enabled extension runs in its own isolated systemd unit (`kvarts-ext@<id>.service`):

* **Crash & hang isolation:** a crash, QML load error, or freeze affects only that extension. After 4 crashes in a
  minute or 2 hangs in 10 minutes, `kvarts-shelld` disables the extension in `~/.local/state/kvarts/disabled.toml` and
  notifies the user with **Details** and **Enable again**.
* **Resource limits (cgroups v2):** software rendering by default (`MemoryHigh=128M`, `MemoryMax=256M`, `CPUQuota=50%`,
  `TasksMax=32`, `KillMode=control-group`, `OOMPolicy=kill`). Set `gpu = true` in `kvarts.toml` only if your extension
  uses GPU shaders (`ShaderEffect`); it then runs in `kvarts-ext-gpu@<id>.service`.
* **Per-extension permissions & `bwrap` sandbox:** `grants.json` records each extension separately (`ext:<id>`). When
  `bwrap` (bubblewrap) is installed and `exec` is not declared, `kvarts-ext-run` launches the extension inside a kernel
  sandbox: `--unshare-net` unless `net.internet` is granted, `--tmpfs $HOME` (hiding `~/.ssh`, browser profiles, and
  personal files) unless `files.home` is granted, read-only `$XDG_RUNTIME_DIR/kvarts` sockets, and isolated
  `~/.local/share/kvarts/ext-data/<id>/`.
* **Emergency stop:** `kvarts-ctl ext off` (or Settings → Extensions → Safety → Safe mode) stops all running
  extensions immediately without losing your enabled list.

## Package layout

Install user extensions in `~/.local/share/kvarts/extensions/<id>/` (or via Settings → Extensions → **Install from file…**):

```
my-extension/
  kvarts.toml        manifest (`slot = "extension"`, `api = 1`)
  Main.qml           root QML component (`Scope` or `PanelWindow`)
  settings.toml      optional: automatically shown when clicking "Settings" on the extension
  i18n/ru.po         optional: translations
```

## Settings (`settings.toml`)

Inside an extension's `settings.toml`, you do **not** need `extends` or long key prefixes:

* Keys without a dot (e.g. `key = "opacity"`) are automatically prefixed to `extensions.<id>.opacity`.
* Read them in QML with `Config.pkg("opacity", 45)` — edits from Settings update live without restarting the unit.
* Keyboard actions may still use `extends = "shortcuts"` with `kind = "shortcut"`, `shortcut = "toggle"` (automatically
  scoped to `kvarts/extensions.<id>.toggle`) and `KeyAction { name: "extensions.<id>.toggle" }`.

## Extension APIs (`import Kvarts 1.0`)

* **`ExtStore`**: per-extension persistent JSON file (`~/.local/share/kvarts/ext-data/<id>/store.json`) for notes, lists, or
  state (`ExtStore.data`, `get`, `set`, `put`, `remove`, `clear`, `flush`). Needs no permissions.
* **`Workspaces`** (`windows.read` to list, `windows.control` to switch/move): `Workspaces.list`, `current`,
  `currentIndex`, `count`, `switchTo(idOrIndex)`, `next()`, `previous()`, `moveWindow(winId, deskIdOrIndex)`,
  `windowsOn(deskIdOrIndex)`.
* **`AppMenu`** (`windows.read` to read, `windows.control` to trigger): global application menu bar
  (`com.canonical.AppMenu.Registrar` + `com.canonical.dbusmenu`) for the active window: `AppMenu.watch()` / `unwatch()`,
  `available`, `items`, `aboutToShow(id)`, `trigger(id)`, `refresh()`.
* **`Media.palette`** (`permissions = ["media"]`): lazy cover-art palette `{ dominant, accent, light, dark }` extracted
  from `Media.art` via `kvarts-cutout palette` (call `Media.watchPalette()` / `Media.unwatchPalette()`).
* **`Devices`**: reactive hardware/connection events (`Devices.watch()` / `unwatch()`, `Devices.lastEvent`, signals
  `powerChanged`, `bluetoothChanged`, `screenChanged`, `audioOutputChanged`).
* **`Sound`**: `Sound.play(name)` plays a freedesktop sound-theme event (e.g. `"bell"`, `"complete"`) or a package-local
  audio file (`.ogg`/`.wav`/`.mp3`/`.opus`), honoring `Settings → Sound → Play event sounds` (`Sound.enabled`).
* **`SystemLoad`**: `cpu`, `memory`, `disk`, `temperature`, `down`, `up`, `uptime`, plus GPU & fans (`gpu`, `gpuTemp`,
  `gpuMem`, `gpuMemUsed`, `gpuMemTotal`, `gpuName`, `gpuFanPercent`, `gpuHistory`, `fanRpm`, `fans`). Call
  `SystemLoad.watch()` / `SystemLoad.unwatch()`.
* **`Network.fetch(url[, opts], cb)`** (`permissions = ["net.internet"]`): controlled HTTP(S) GET via `kvarts-netd`,
  honoring the system proxy, with optional `{ headers, cache, maxBytes }`; callback gets
  `{ ok, status, body, json, contentType, error }`.
* **`Windows` geometry** (`permissions = ["windows.read"]`): `Windows.activeWindow`, `Windows.activeGeometry`,
  `Windows.geometryOf(id)`, `Windows.visibleOn(screen)`, and signal `Windows.geometryChanged(id, rect)`.

## Validation and CLI

```bash
kvarts-ctl ext check ./my-extension
kvarts-ctl ext list
kvarts-ctl ext enable my-extension
kvarts-ctl ext disable my-extension
kvarts-ctl ext off    # emergency safe mode
kvarts-ctl ext on
```

See `activate-linux/` in this folder for a complete working example.
