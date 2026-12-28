#!/bin/bash
# Takes pictures of Kvarts for the README without showing anything of the person at the computer.
# Usage: demo.sh OUT_DIR SCENE.sh      (SCENE runs inside the session; `shot NAME` saves OUT_DIR/NAME.png)
#
# The session gets an invented user, host and home folder; the real home, drives, network, buses, sound and clipboard
# are not there at all. So a picture cannot show them by mistake. Needs: cargo build --release, bubblewrap, python-gobject.
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd); OUT=$(realpath -m "$1"); SCENE=$(realpath "$2"); mkdir -p "$OUT"
SIZE=${KVARTS_DEMO_SIZE:-1920x1080}; LANG_=${KVARTS_DEMO_LANG:-en_US.UTF-8}
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
H=$W/home; D=$H/.local/share; mkdir -p "$D/kvarts" "$D/fonts" "$H/.config/fontconfig/conf.d" "$W/etc" "$W/bin"
cp -r "$ROOT/packages" "$D/kvarts/builtin"; cp "$ROOT/slots.toml" "$D/kvarts/"; cp "$ROOT"/fonts/*.ttf "$D/fonts/"
# the shelf and notifications hide from screen capture by their window type; here they may be seen
sed -i 's/WlrLayershell.namespace: "utility"/WlrLayershell.namespace: "demo"/' "$D"/kvarts/builtin/{shelves,notifications}/*/*.qml "$D"/kvarts/qml/Kvarts/Controls/NotificationPopups.qml
[ ! -d ~/.local/lib/kvarts/plugins ] || { mkdir -p "$H/.local/lib/kvarts"; cp -r ~/.local/lib/kvarts/plugins "$H/.local/lib/kvarts/"; }   # the window frame
cp "$ROOT/session/fontconfig-kvarts.conf" "$H/.config/fontconfig/conf.d/"
sed -i "/id: \"disks\"/s/(picker.places || \[\])/[]/" "$D/kvarts/builtin/file-pickers/kvarts/Side.qml"      # the sizes of the real drives
python3 "$ROOT/docs/media/demo_files.py" "$H" "$ROOT"
echo "kvarts:x:$(id -u):$(id -g):Kvarts:/home/kvarts:/bin/bash" >"$W/etc/passwd"; echo "root:x:0:0::/root:/bin/bash" >>"$W/etc/passwd"
printf 'kvarts:x:%s:\nroot:x:0:\n' "$(id -g)" >"$W/etc/group"; echo kvarts >"$W/etc/hostname"
mkdir -p "$W/apps" "$W/empty"      # a handful of ordinary programs instead of the installed ones
for a in firefox org.kde.dolphin org.kde.konsole org.kde.kate org.gnome.TextEditor org.inkscape.Inkscape gimp blender mpv; do
  [ ! -f /usr/share/applications/$a.desktop ] || cp /usr/share/applications/$a.desktop "$W/apps/"; done
cp "$ROOT"/session/*.desktop "$W/apps/" 2>/dev/null || true; I=$D/icons/hicolor; mkdir -p "$I/scalable/apps" "$I/512x512/apps"
cp "$ROOT"/session/kvarts-*.svg "$I/scalable/apps/"; cp "$ROOT"/session/kvarts-*.png "$I/512x512/apps/"
cp "$ROOT/docs/media/shot.py" "$W/bin/shot"; chmod +x "$W/bin/shot"
exec 3>&1
bwrap --dev-bind / / --unshare-pid --unshare-net --unshare-uts --hostname kvarts --proc /proc --die-with-parent --clearenv \
  --tmpfs /home --bind "$H" /home/kvarts --tmpfs /mnt --tmpfs /run/media --tmpfs /opt --ro-bind "$ROOT" /opt/kvarts \
  --ro-bind "$W/etc/passwd" /etc/passwd --ro-bind "$W/etc/group" /etc/group --ro-bind "$W/etc/hostname" /etc/hostname \
  --tmpfs /tmp --dir /tmp/run --chmod 0700 /tmp/run --bind "$OUT" /tmp/out --ro-bind "$SCENE" /tmp/scene.sh --ro-bind "$W/bin" /tmp/bin \
  --ro-bind "$W/apps" /usr/share/applications --ro-bind "$W/empty" /sys/class/drm --ro-bind "$W/empty" /sys/devices/virtual/dmi/id \
  --tmpfs /run/user --tmpfs /run/dbus --tmpfs /var/lib/AccountsService \
  --setenv HOME /home/kvarts --setenv USER kvarts --setenv LOGNAME kvarts --setenv LANG "$LANG_" --setenv XDG_RUNTIME_DIR /tmp/run \
  --setenv PATH /tmp/bin:/opt/kvarts/target/release:/opt/kvarts/scripts:/usr/bin --setenv XDG_CURRENT_DESKTOP Kvarts \
  --setenv KVARTS_RUNTIME_DIR /tmp/run/kvarts --setenv KVARTS_WM_SCRIPT /opt/kvarts/kwin/scripts/kvarts-wm/contents/code/main.js \
  --setenv QML_IMPORT_PATH /opt/kvarts/shell/qml --setenv KVARTS_I18N_DIR /opt/kvarts/i18n --setenv KVARTS_NO_APPLY 1 \
  --setenv KVARTS_SETTINGS_PATH /opt/kvarts/settings --setenv KVARTS_THEMES_PATH /opt/kvarts/themes --setenv KVARTS_RESTORE_PATH /opt/kvarts/restore \
  --setenv KVARTS_CONFIG_DIR /home/kvarts/.config/kvarts --setenv KVARTS_SANDBOXED 1 --setenv QT_PLUGIN_PATH /home/kvarts/.local/lib/kvarts/plugins --setenv TZ UTC --setenv KWIN_SCREENSHOT_NO_PERMISSION_CHECKS 1 \
  --setenv SIZE "$SIZE" --chdir /home/kvarts \
  dbus-run-session -- bash -c '
    log=/tmp/out/log; : >$log
    kvarts-wmdeco style=kvarts cut=1 radius=10 p_paper=#111111 p_well=#080808 p_ink=#d8d8d8 p_faint=#828282 p_line=#303030 p_accent=#f2f2f2 p_red=#e2342a p_raised=#242424 >>$log 2>&1
    kwin_wayland --socket demo --virtual --width ${SIZE%x*} --height ${SIZE#*x} --no-lockscreen --no-global-shortcuts >>$log 2>&1 &
    for i in $(seq 50); do [ -S $XDG_RUNTIME_DIR/demo ] && break; sleep .2; done
    export WAYLAND_DISPLAY=demo QT_QPA_PLATFORM=wayland
    dbus-update-activation-environment WAYLAND_DISPLAY QT_QPA_PLATFORM
    for d in configd notifyd wmd shelld filed searchd clipd; do kvarts-$d >>$log 2>&1 & sleep .5; done
    for s in ${KVARTS_DEMO_SLOTS:-wallpaper panel launcher notifications osd session-menu aux shortcuts shelf}; do KVARTS_SLOT=$s quickshell -p /opt/kvarts/shell/kvarts >>$log 2>&1 & done
    sleep 5; . /tmp/scene.sh; kill $(jobs -p) 2>/dev/null; true'
