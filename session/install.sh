#!/bin/bash
# Installs the Kvarts session for the current user (+ one pkexec step for /usr/share and /usr/local, when files there change).
# From a copy of the repository it builds first (session/build.sh); a finished tree (release.toml, bin/) is only installed.
# KVARTS_PREBUILT=1  no cargo build, the binaries are already in ~/.local/bin (vm/deploy.sh copies them)
# KVARTS_NO_ROOT=1   skip the pkexec step
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
U=~/.config/systemd/user
. "$ROOT/session/parts.sh"
# Everything is copied, never symlinked into the repo: the installed session must be one build. With links, the
# next login ran new QML and KWin scripts against the old binaries (that is how the shortcuts were lost).
# The old target is removed first, so a link left by an older install is never written through.
# The copy is made first and swapped in with renames, so that an interrupted install leaves the old target (or the
# new one), never a missing one.
put() {
  rm -rf "$2.new" "$2.old"; cp -a "$1" "$2.new"
  if [ -e "$2" ] || [ -L "$2" ]; then mv -T "$2" "$2.old"; fi
  if mv -T "$2.new" "$2"; then rm -rf "$2.old"; else [ ! -e "$2.old" ] || mv -T "$2.old" "$2"; return 1; fi
}
T=${CARGO_TARGET_DIR:-$ROOT/target}
BIN=$T/release
if [ -e "$ROOT/release.toml" ]; then BIN=$ROOT/bin
elif [ -z "${KVARTS_PREBUILT:-}" ]; then "$ROOT/session/build.sh"; fi
# nothing is touched before everything is known to be there
[ -n "${KVARTS_PREBUILT:-}" ] || for b in "${bins[@]}"; do
  [ -x "$BIN/kvarts-$b" ] || { echo "error: $BIN/kvarts-$b is missing" >&2; exit 1; }; done
for p in "${tree[@]}"; do [ -e "$ROOT/$p" ] || { echo "error: $ROOT/$p is missing" >&2; exit 1; }; done
# The files outside the home folder: the session entry and the portal descriptors. "from to", from in session/
system_files="kvarts-session /usr/local/bin/kvarts-session
kvarts.desktop /usr/share/wayland-sessions/kvarts.desktop
kvarts-portals.conf /usr/share/xdg-desktop-portal/kvarts-portals.conf
kvarts.portal /usr/share/xdg-desktop-portal/portals/kvarts.portal
kvarts-settings.portal /usr/share/xdg-desktop-portal/portals/kvarts-settings.portal
kvarts-screen.portal /usr/share/xdg-desktop-portal/portals/kvarts-screen.portal
org.freedesktop.impl.portal.desktop.kvarts.service /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.service
org.freedesktop.impl.portal.desktop.kvarts.settings.service /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.settings.service
org.freedesktop.impl.portal.desktop.kvarts.screen.service /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.screen.service"
if [ -z "${KVARTS_NO_ROOT:-}" ]; then
  changed=''
  while read -r from to; do cmp -s "$ROOT/session/$from" "$to" || changed=1; done <<<"$system_files"
  # one password prompt, only when one of them changed, and before anything else: if it is refused, nothing has changed
  # (77 tells kvarts-update so; with KVARTS_ROOT_OPTIONAL=1 the rest is installed all the same)
  # shellcheck disable=SC2016  # the inner shell expands it
  [ -z "$changed" ] || ${ELEVATE:-pkexec} sh -c 'set -e; printf "%s\n" "$2" | while read -r from to; do
      mode=644; [ "$from" != kvarts-session ] || mode=755
      install -D -m"$mode" "$1/session/$from" "$to"; done' sh "$ROOT" "$system_files" ||
    { echo "error: the system files were not installed" >&2; [ -n "${KVARTS_ROOT_OPTIONAL:-}" ] || exit 77; }
fi
mkdir -p ~/.local/bin ~/.config/quickshell ~/.local/share/kwin/scripts "$U"
# what is installed (session/parts.sh); it is away until the files are all in place, so without it an install broke off
rm -f ~/.local/share/kvarts/release.toml
[ -n "${KVARTS_PREBUILT:-}" ] || install -m755 "${bins[@]/#/$BIN/kvarts-}" ~/.local/bin/
# prebuilt means "I put them there": say so when this repository holds newer ones, or old daemons run under a new shell
[ -z "${KVARTS_PREBUILT:-}" ] || for b in ~/.local/bin/kvarts-*; do n="$T/release/${b##*/}"
  [ ! "$n" -nt "$b" ] || cmp -s "$n" "$b" || { echo "error: $b is older than $n; run without KVARTS_PREBUILT" >&2; exit 1; }; done
install -m755 "$ROOT"/scripts/kvarts-* ~/.local/bin/
# the Kvarts QML API (`import Kvarts`, `import Kvarts.Controls`), found through QML_IMPORT_PATH (kvarts-slot@.service).
# Before the shell: a running one reloads as soon as its files change, and must already find what they import
mkdir -p ~/.local/share/kvarts
put "$ROOT/shell/qml" ~/.local/share/kvarts/qml
put "$ROOT/shell/kvarts" ~/.config/quickshell/kvarts
mkdir -p ~/.local/share/kvarts ~/.local/share/applications
put "$ROOT/settings" ~/.local/share/kvarts/settings.d
put "$ROOT/packaging/arch/packages.sh" ~/.local/share/kvarts/packages.sh   # kvarts-update looks whether one is missing
put "$ROOT/themes" ~/.local/share/kvarts/themes
put "$ROOT/restore" ~/.local/share/kvarts/restore.d
put "$ROOT/gtk" ~/.local/share/kvarts/gtk   # the look of GTK windows (kvarts-look gtk)
# the cursor theme (drawn by cursors/build.py); chosen in Settings like any other
mkdir -p ~/.local/share/icons
put "$ROOT/cursors/kvarts" ~/.local/share/icons/kvarts
# the cursor of the standard look (THIRD-PARTY.md), unless the system or the user has it already
[ -e /usr/share/icons/Bibata-Modern-Classic ] || [ -e ~/.local/share/icons/Bibata-Modern-Classic ] ||
  put "$ROOT/cursors/Bibata-Modern-Classic" ~/.local/share/icons/Bibata-Modern-Classic
# the fonts of the themes (OFL), and the rule that pairs each with a face that has Cyrillic
mkdir -p ~/.local/share/fonts ~/.config/fontconfig/conf.d
put "$ROOT/fonts" ~/.local/share/fonts/kvarts
put "$ROOT/session/fontconfig-kvarts.conf" ~/.config/fontconfig/conf.d/60-kvarts.conf
fc-cache -f ~/.local/share/fonts >/dev/null 2>&1 || true
# the slot registry: which roles a package can fill, with the default package of each (docs/ARCHITECTURE.md §3)
put "$ROOT/slots.toml" ~/.local/share/kvarts/slots.toml
# translations (gettext catalogs); the user's own go to ~/.local/share/kvarts/i18n
put "$ROOT/i18n" ~/.local/share/kvarts/i18n.d
# Kvarts' own packages (frames, panels, notifications, launchers, animations); the user's go next to it
[ -L ~/.local/share/kvarts/decorations ] && rm ~/.local/share/kvarts/decorations   # older installs linked the repo here
put "$ROOT/packages" ~/.local/share/kvarts/builtin
# Kvarts' own rices (whole looks, docs/RICES.md); after the packages, whose folder they stand in
put "$ROOT/rices" ~/.local/share/kvarts/builtin/rices
# the window-frame renderer of kvarts-deco (render.qml + a stand-in for KWin's decoration module)
put "$ROOT/shell/deco" ~/.local/share/kvarts/deco
# every part in every state, and the pictures of rices (kvarts-ctl rice show, preview)
put "$ROOT/shell/showcase" ~/.local/share/kvarts/showcase
# the host of the login screen preview (scripts/kvarts-greeter)
put "$ROOT/shell/greeter" ~/.local/share/kvarts/greeter-host
# the pure-QtQuick lockscreen host for kscreenlocker_greet (PLASMA_DEFAULT_SHELL=org.kvarts.lockscreen)
mkdir -p ~/.local/share/plasma/shells
put "$ROOT/shell/lockscreen" ~/.local/share/plasma/shells/org.kvarts.lockscreen
cat > ~/.local/share/plasma/shells/org.kvarts.lockscreen/contents/lockscreen/state.js <<EOF
.pragma library
var data = {"packageUrl":"file://$HOME/.local/share/kvarts/builtin/lockscreen/kvarts/Main.qml","fallbackUrl":"file://$HOME/.local/share/kvarts/builtin/lockscreen/kvarts/Main.qml","theme":{},"lockscreen":{},"i18n":{}};
EOF
# fastfetch with the Kvarts logo (kvarts-fetch); ~/.config/fastfetch is replaced only if it is ours or absent
put "$ROOT/session/fastfetch" ~/.local/share/kvarts/fastfetch
if [ ! -e ~/.config/fastfetch/config.jsonc ] || head -1 ~/.config/fastfetch/config.jsonc | grep -q '^// Kvarts'; then
  mkdir -p ~/.config/fastfetch; cp "$ROOT/session/fastfetch/config.jsonc" ~/.config/fastfetch/config.jsonc
fi
# what a picture drawn inside KWin takes in place of Quickshell (kvarts-kwin-kit)
put "$ROOT/kwin/kit" ~/.local/share/kvarts/kwin-kit
# the Alt+Tab switcher (staged from packages/switchers/kvarts into KWin's tabbox folder)
mkdir -p ~/.local/share/kwin/tabbox
~/.local/bin/kvarts-switcher --stage kvarts
# the screen-edge snap preview (staged from packages/snap/kvarts into ~/.local/share/kvarts/snap-active)
~/.local/bin/kvarts-snap --stage kvarts
# the widget style of Qt programs (their dialogs), found through QT_PLUGIN_PATH (kvarts-session)
"$ROOT/qt/style/build.sh" ~/.local/lib/kvarts/plugins || echo "warning: the Qt widget style did not build (needs g++)" >&2
# the Qt platform theme: qt6ct + the Kvarts file dialog for every Qt program (kvarts-session picks it up)
put "$ROOT/qt/platformtheme" ~/.local/share/kvarts/qt-platformtheme
~/.local/share/kvarts/qt-platformtheme/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the Qt platform theme did not build (needs g++, Qt private headers); Qt programs keep their own file dialog" >&2
# menus of Qt programs are drawn by the shell: a library that the platform theme loads
"$ROOT/qt/menu/build.sh" ~/.local/lib/kvarts/plugins || echo "warning: the Qt menu library did not build (needs g++, Qt Widgets); Qt programs keep their own menus" >&2
# menus of GTK 4 programs are drawn by the shell: a module every GTK 4 program loads (GTK_PATH, kvarts-session)
"$ROOT/gtk/module4/build.sh" ~/.local/lib/kvarts/gtk || echo "warning: the GTK 4 menu module did not build (needs gcc, gtk4); those programs keep their own menus" >&2
# Kvarts' window-frame plugin for KWin (found through QT_PLUGIN_PATH, kvarts-kwin.service); frames fall back
# to Aurorae without it, and then have no resize area outside their border
put "$ROOT/kwin/frame" ~/.local/share/kvarts/kwin-frame
~/.local/share/kvarts/kwin-frame/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin frame plugin did not build (needs g++)" >&2
# mouse buttons as shortcuts: a KWin effect; its source is installed, kvarts-kwin.service rebuilds it after updates
put "$ROOT/kwin/mouse" ~/.local/share/kvarts/kwin-mouse
~/.local/share/kvarts/kwin-mouse/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin mouse plugin did not build (needs g++)" >&2
# uniform rounded corners & pinned-window border for all windows (SSD + CSD): a KWin effect
put "$ROOT/kwin/corners" ~/.local/share/kvarts/kwin-corners
~/.local/share/kvarts/kwin-corners/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin corners plugin did not build (needs g++)" >&2
# snow over the wallpaper, on windows and on the taskbar: a KWin effect, loaded by kvarts-wmd only while it is on
put "$ROOT/kwin/snow" ~/.local/share/kvarts/kwin-snow
~/.local/share/kvarts/kwin-snow/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin snow plugin did not build (needs g++)" >&2
# windows glide to their new size and place (snapping, maximising): a scripted KWin effect
mkdir -p ~/.local/share/kwin/effects
put "$ROOT/kwin/stretch" ~/.local/share/kwin/effects/kvartsstretch
put "$ROOT/kwin/unlock" ~/.local/share/kwin/effects/kvartsunlock
# English layout and no Caps Lock while a password is asked for: a KWin plugin
put "$ROOT/kwin/password" ~/.local/share/kvarts/kwin-password
~/.local/share/kvarts/kwin-password/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin password keyboard plugin did not build (needs g++)" >&2
# shaking the pointer while something is dragged calls the shelf: a KWin plugin
put "$ROOT/kwin/shake" ~/.local/share/kvarts/kwin-shake
~/.local/share/kvarts/kwin-shake/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin shake plugin did not build (needs g++)" >&2
# glass under the surfaces of the shell: a KWin effect, loaded by kvarts-wmd only while glass is asked for
put "$ROOT/kwin/glass" ~/.local/share/kvarts/kwin-glass
~/.local/share/kvarts/kwin-glass/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin glass plugin did not build (needs g++)" >&2
# wobbly windows and the magic lamp: KWin effects
put "$ROOT/kwin/motion" ~/.local/share/kvarts/kwin-motion
~/.local/share/kvarts/kwin-motion/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin effects of moving windows did not build (needs g++)" >&2
# black or blurred shapes in place of windows hidden from screen sharing: a KWin effect (reads kwin-motion/share.h)
put "$ROOT/kwin/veil" ~/.local/share/kvarts/kwin-veil
~/.local/share/kvarts/kwin-veil/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin veil plugin did not build (needs g++)" >&2
# the wallpaper from KWin's first frame, until the desktop is there: a KWin plugin
put "$ROOT/kwin/curtain" ~/.local/share/kvarts/kwin-curtain
~/.local/share/kvarts/kwin-curtain/build.sh ~/.local/lib/kvarts/plugins || echo "warning: the KWin curtain plugin did not build (needs g++)" >&2
# HDR before the boot splash: built and used only by `kvarts-splash trial on`
put "$ROOT/early-screen" ~/.local/share/kvarts/early-screen
install -m644 "$ROOT/session/kvarts-settings.desktop" ~/.local/share/applications/kvarts-settings.desktop
install -D -m644 "$ROOT/session/kvarts-settings.svg" ~/.local/share/icons/hicolor/scalable/apps/kvarts-settings.svg
install -m644 "$ROOT/session/kvarts-taskmgr.desktop" ~/.local/share/applications/kvarts-taskmgr.desktop
install -D -m644 "$ROOT/session/kvarts-taskmgr.svg" ~/.local/share/icons/hicolor/scalable/apps/kvarts-taskmgr.svg
install -m644 "$ROOT/session/kvarts-equalizer.desktop" ~/.local/share/applications/kvarts-equalizer.desktop
install -D -m644 "$ROOT/session/kvarts-equalizer.svg" ~/.local/share/icons/hicolor/scalable/apps/kvarts-equalizer.svg
install -m644 "$ROOT/session/kvarts-files.desktop" ~/.local/share/applications/kvarts-files.desktop
install -D -m644 "$ROOT/session/kvarts-files.png" ~/.local/share/icons/hicolor/512x512/apps/kvarts-files.png
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor >/dev/null 2>&1 || true
update-desktop-database ~/.local/share/applications >/dev/null 2>&1 || true
xdg-mime default kvarts-files.desktop inode/directory >/dev/null 2>&1 || true
put "$ROOT/kwin/scripts/kvarts-wm" ~/.local/share/kwin/scripts/kvarts-wm
# window previews on the taskbar: KWin lets a program take pictures of windows only if its desktop file says so
sed "s|@BIN@|$HOME/.local/bin|" "$ROOT/session/kvarts-wmd.desktop" > ~/.local/share/applications/kvarts-wmd.desktop
kbuildsycoca6 >/dev/null 2>&1 || true
# older installs ran the whole shell as one process, kvarts-shell.service; it is now one kvarts-slot@<slot>.service
# per slot (docs/ARCHITECTURE.md §7): stop the old one and forget its unit (it also rid the stale `wants` link)
if [ -L "$U/kvarts-shell.service" ] || [ -e "$U/kvarts-shell.service" ]; then
  systemctl --user stop kvarts-shell.service 2>/dev/null || true
  rm -f "$U/kvarts-shell.service"
fi
# older installs started KDE's polkit agent; the `polkit` slot is the agent now
if [ -L "$U/kvarts-polkit.service" ]; then
  systemctl --user stop kvarts-polkit.service 2>/dev/null || true
  rm -f "$U/kvarts-polkit.service"
fi
for f in "$ROOT"/session/systemd/*.service "$ROOT"/session/systemd/*.target "$ROOT"/session/systemd/*.path "$ROOT"/session/systemd/*.timer; do put "$f" "$U/$(basename "$f")"; done
mkdir -p ~/.local/share/dbus-1/services
put "$ROOT/session/org.freedesktop.impl.portal.desktop.kvarts.service" ~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.service
put "$ROOT/session/org.freedesktop.impl.portal.desktop.kvarts.settings.service" ~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.settings.service
put "$ROOT/session/org.freedesktop.impl.portal.desktop.kvarts.screen.service" ~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.kvarts.screen.service
put "$ROOT/session/org.freedesktop.FileManager1.service" ~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service
rm -f "$U/plasma-xdg-desktop-portal-kde.service.d/kvarts.conf"
# slots without GPU shaders run on the CPU renderer (no GL context per process: saves 50-80 MiB each).
# notifications, osd, session-menu, clipboard, overview, recorder, shortcuts, file-picker, file-manager, shelf share one `aux` process.
for s in notifications osd session-menu clipboard shelf overview recorder shortcuts file-picker file-manager; do
  systemctl --user stop "kvarts-slot@$s.service" 2>/dev/null || true
  rm -rf "$U/kvarts-slot@$s.service.d"
done
for s in polkit aux; do
  mkdir -p "$U/kvarts-slot@$s.service.d"
  put "$ROOT/session/systemd/slot-software.conf" "$U/kvarts-slot@$s.service.d/software.conf"
done
# legacy Plasma-widget helpers (this machine only) must not run in the Kvarts session
rm -f "$U"/plasma-plasmashell.service.d/kvarts-session.conf "$U"/plasma-ksplash.service.d/kvarts-session.conf "$U"/graphical-session.target.wants/kvarts-{wmd,notifyd,shell}.service "$U"/*.wants/kvarts-shell.service
for s in kvarts-tasks-helper kvarts-tray-helper kvarts-panel-sync; do
  mkdir -p "$U/$s.service.d"
  printf '[Unit]\nConditionPathExists=!%%t/kvarts/session-active\n' > "$U/$s.service.d/kvarts-session.conf"
done
# a copy stays: kvarts-update compares the next version with this one, and can come back to it
keep=${XDG_STATE_HOME:-$HOME/.local/state}/kvarts/update/builds
mkdir -p "$keep"
if [ -e "$ROOT/release.toml" ]; then
  keep=$keep/$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/release.toml")
  [ "$ROOT" -ef "$keep" ] || put "$ROOT" "$keep"
  put "$ROOT/release.toml" ~/.local/share/kvarts/release.toml
else
  keep=$keep/$(kvarts_version "$ROOT")
  # one of the same version may be older than what is installed now
  rm -rf "$keep" "$keep.new"; mkdir "$keep.new"
  if fill_tree "$ROOT" "$keep.new" ~/.local/bin source; then mv -T "$keep.new" "$keep"
  else rm -rf "$keep.new"; echo "warning: no copy was kept, kvarts-update cannot come back to this build" >&2; fi
  release_info "$ROOT" source > ~/.local/share/kvarts/release.toml
fi
# the packages this version needs; none is missing when kvarts-update or the installer above runs this
lacks=$(~/.local/bin/kvarts-update packages 2>/dev/null) || lacks=
if [ -n "$lacks" ]; then
  echo "Packages are missing: $lacks"
  [ -z "${KVARTS_NO_ROOT:-}${KVARTS_ROOT_OPTIONAL:-}" ] && ~/.local/bin/kvarts-update packages install ||
    echo "Install them with: kvarts-update packages install"
fi
# ensure system services (NetworkManager, bluetooth), Kvarts boot splash (Plymouth) and login screen (greetd)
# are installed and enabled — both on fresh installs and on updates from older versions (e.g. migrating off plasmalogin/sddm).
# Run BEFORE restarting kvarts-authd/kvarts-configd below so the running polkit agent and config.sock stay available.
if [ -z "${KVARTS_NO_ROOT:-}" ] && [ -z "${KVARTS_NO_BOOT:-}" ]; then
  need_services=''
  if systemctl list-unit-files NetworkManager.service >/dev/null 2>&1 \
     && ! systemctl is-enabled --quiet NetworkManager.service 2>/dev/null \
     && ! systemctl is-active --quiet NetworkManager.service 2>/dev/null; then
    other_net=''
    for s in systemd-networkd.service iwd.service dhcpcd.service connman.service; do
      if systemctl is-active --quiet "$s" 2>/dev/null; then other_net=$s; break; fi
    done
    [ -n "$other_net" ] || need_services="${need_services:+$need_services }NetworkManager.service"
  fi
  if systemctl list-unit-files bluetooth.service >/dev/null 2>&1 \
     && ! systemctl is-enabled --quiet bluetooth.service 2>/dev/null \
     && ! systemctl is-active --quiet bluetooth.service 2>/dev/null; then
    need_services="${need_services:+$need_services }bluetooth.service"
  fi

  need_splash=''
  if command -v plymouth-set-default-theme >/dev/null 2>&1 && [ -x ~/.local/bin/kvarts-splash ]; then
    cur_theme=$(plymouth-set-default-theme 2>/dev/null || true)
    if [ "$cur_theme" != kvarts ] || [ ! -f /usr/share/plymouth/themes/kvarts/splash.script ]; then
      need_splash=1
    fi
  fi

  need_greeter=''
  need_greeter_enable=''
  if command -v greetd >/dev/null 2>&1 && [ -x ~/.local/bin/kvarts-greeter ]; then
    if ! systemctl is-enabled --quiet greetd.service 2>/dev/null; then
      need_greeter=1
      need_greeter_enable=1
    elif [ ! -f /usr/local/share/kvarts-greeter/host/shell.qml ] \
         || ! cmp -s ~/.local/bin/kvarts-greeter /usr/local/bin/kvarts-greeter 2>/dev/null; then
      need_greeter=1
    fi
  fi

  if [ -n "$need_services" ] || [ -n "$need_splash" ] || [ -n "$need_greeter" ]; then
    boot_tmp=$(mktemp -d)
    splash_dir=''
    greeter_dir=''
    if [ -n "$need_splash" ]; then
      if ~/.local/bin/kvarts-splash build --out "$boot_tmp/splash"; then
        splash_dir="$boot_tmp/splash"
      else
        echo "warning: could not build Kvarts boot splash (run 'kvarts-splash apply' later)" >&2
      fi
    fi
    if [ -n "$need_greeter" ]; then
      if ~/.local/bin/kvarts-greeter export "$boot_tmp/greeter"; then
        greeter_dir="$boot_tmp/greeter"
      else
        echo "warning: could not export Kvarts login screen (run 'kvarts-greeter apply' later)" >&2
      fi
    fi
    if [ -n "$need_services" ] || [ -n "$splash_dir" ] || [ -n "$greeter_dir" ]; then
      # single elevation prompt for services + boot splash + login screen
      # shellcheck disable=SC2016
      ${ELEVATE:-pkexec} sh -c 'set -e
        bin="$1"; svcs="$2"; splash="$3"; greeter="$4"; en_greeter="$5"
        if [ -n "$svcs" ]; then
          # shellcheck disable=SC2086
          systemctl enable --now $svcs || true
        fi
        if [ -n "$splash" ]; then
          python3 -I "$bin/kvarts-splash" --install "$splash"
        fi
        if [ -n "$greeter" ]; then
          python3 -I "$bin/kvarts-greeter" --install "$greeter"
          if [ -n "$en_greeter" ]; then
            python3 -I "$bin/kvarts-greeter" enable
          fi
        fi
      ' sh "$HOME/.local/bin" "$need_services" "$splash_dir" "$greeter_dir" "$need_greeter_enable" ||
        echo "warning: boot splash / login screen setup was skipped (run 'kvarts-splash apply' and 'kvarts-greeter apply && sudo kvarts-greeter enable' later)" >&2
    fi
    rm -rf "$boot_tmp"
  fi
fi
systemctl --user daemon-reload
# a running Kvarts session moves to the new build at once (not KWin: restarting it would end the session)
if systemctl --user is-active --quiet kvarts-session.target; then
  systemctl --user try-restart kvarts-{configd,shelld,wmd,notifyd,sessiond,authd,searchd,netd,clipd,filed,recordd,equalizer}.service 'kvarts-slot@*.service' 'kvarts-ext@*.service' 'kvarts-ext-gpu@*.service'
  systemctl --user start kvarts-session.target
  # what this version adds to the parts that come later in a login
  ! systemctl --user is-active --quiet kvarts-late.target || systemctl --user start --no-block kvarts-late.target
  # kvarts-wmd remembers windows only after this has run in the session
  systemctl --user start --no-block kvarts-reopen.service
fi
if [ -n "${KVARTS_NO_ROOT:-}" ]; then echo "Kvarts session files updated (system files skipped)."
elif systemctl --user is-active --quiet kvarts-session.target; then echo "Kvarts is installed."
else echo "Kvarts session installed. Reboot to start with the Kvarts boot splash and login screen."; fi
