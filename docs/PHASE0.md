# Phase 0 — spikes (2026-12-09, KWin 6.8.4, Qt 6.12.1, Quickshell 0.3.2, RTX 4060 / 620.85)

| # | Question | Result |
|---|----------|--------|
| 1 | Can an external shell list/control windows? | **Not natively.** KWin exposes `zwlr_layer_shell_v1` but NOT `wlr-foreign-toplevel` / `ext-foreign-toplevel-list`, so Quickshell's ToplevelManager is empty. `org_kde_plasma_window_management` is advertised but restricted and unsupported by Quickshell. **Solved with a bridge:** `kvarts-wmd` (Rust) + KWin script `kvarts-wm` → unix socket `$XDG_RUNTIME_DIR/kvarts/wm.sock`, JSON lines (`kvarts-proto`). Verified: snapshot, upsert/remove/active events, minimize/restore/activate commands; Quickshell reads it via `Quickshell.Io.Socket`. |
| 2 | Lock screen without plasmashell | KWin has NO `ext-session-lock-v1`. But `org.freedesktop.ScreenSaver` / `org.kde.screensaver` (kscreenlocker via KWin) are separate from plasmashell → reuse for now, own lock UI later needs KWin-side work. |
| 3 | Session without startplasma | plasma-kwin_wayland.service, kded6, ksmserver, powerdevil, polkit agent, xdg-desktop-portal-kde are independent systemd user units → a Kvarts session can reuse them and replace only `plasma-plasmashell.service`. |
| 4 | Global shortcuts | `org.kde.kglobalaccel` is its own service, works without plasmashell. |

Still owned by plasmashell and to be replaced: panels/dock, wallpaper, `org.freedesktop.Notifications`, `org.kde.StatusNotifierWatcher`, OSD, krunner UI.
Risk: Arch's `quickshell` was built against Qt 6.12.0, system has 6.12.1 (warning at start) → package must be rebuilt on Qt bumps; for distribution depend on a matching version or ship a rebuild hook.

## Phase 1 findings: Kvarts session WITHOUT Plasma (tested in a clean Arch VM, 2026-12-09)
Test VM: `vm/run-vm.sh --seed` (Arch cloud image + cloud-init, packages: kwin sddm polkit-kde-agent kded quickshell rust …; NO plasma-desktop / plasma-workspace). `vm/ssh.sh` = ssh into it; `rsync` the repo, run `ELEVATE=sudo session/install.sh`.
Hidden Plasma dependencies found and removed:
1. `startplasma-wayland` (plasma-workspace) → own `kvarts-session` script + `kvarts-session.target` + `kvarts-kwin.service`.
2. `/usr/share/wayland-sessions` does not exist without Plasma → `install -D`.
3. `kvarts-session.target` was not linked by the installer (only `*.service`).
4. systemd user manager does not know `XDG_SESSION_ID/XDG_SEAT/XDG_VTNR` → KWin could not find its logind session; they must be imported before KWin starts.
5. `kwin_wayland_wrapper` ignores `--socket`; KWin itself publishes WAYLAND_DISPLAY/DISPLAY into the systemd env → `kvarts-wayland-ready.service` waits for it before polkit/shell start.
6. `XDG_CURRENT_DESKTOP=KDE` makes Qt load its built-in KDE platform theme, which crashed KWin (`QKdeTheme::createKdeTheme` null deref, Qt 6.12.1) when plasma-integration is absent → session uses `XDG_CURRENT_DESKTOP=Kvarts` and ships `kvarts-portals.conf`.
Result: kwin + wmd + notifyd + polkit + Quickshell dock/popups run, windows are tracked, notifications render.
Open: icon theme / palette.json absent in a clean install (shell falls back to built-in colours), Qt 6.12.0/6.12.1 quickshell warning, no logout/lock yet.
