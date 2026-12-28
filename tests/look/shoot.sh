#!/bin/bash
# tests/look/shoot.sh <outdir>: one PNG per scene of today's look, taken in the hidden test session.
#   KVARTS_ROOT=<tree>  draw another source tree (default: this repository)
#   KVARTS_BIN=<dir>    binaries to run (default: <tree>/target/release, else this repository's); copied first
#   KVARTS_LOOK_ONLY="launcher osd"  only these scenes
#   KVARTS_LOOK_NAME=look…           name of the session (lookbase): with different ones several runs can go at once
#   KVARTS_LOOK_RICE=<folder>        draw this rice instead of the standard look
#   KVARTS_LOOK_THROUGH=<rice>       choose this rice and go back to the standard one before the first picture
#   KVARTS_LOOK_GLASS=1              the real glass of KWin under plates of glass (for looking, not for comparing)
#   KVARTS_LOOK_MEASURE=<file>       also write memory and timing numbers there
#   KVARTS_LOOK_HOOK=<script>        run this in the session instead of the scenes
# Exit status 1 when a scene is missing or never stopped moving.
set -eu
[ $# = 1 ] || { sed -n '2,11s/^# //p' "$0"; exit 2; }
HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../.." && pwd)
SRC=$(cd "${KVARTS_ROOT:-$REPO}" && pwd)
mkdir -p "$1"; OUT=$(cd "$1" && pwd)
RUN=${XDG_RUNTIME_DIR:?}
# a fixed path without the user's name: it shows up in pictures (file manager)
NAME=${KVARTS_LOOK_NAME:-lookbase}; case $NAME in look*) ;; *) echo "shoot.sh: the name has to begin with look" >&2; exit 1 ;; esac
W=$RUN/kvarts-$NAME
exec 7>"$W.lock"; flock -n 7 || { echo "shoot.sh: another run is going on under this name" >&2; exit 1; }
rm -rf "${W:?}"; mkdir -p "$W/bin" "$W/plugins" "$W/root/target" "$W/home" "$W/config/profiles/default"

BIN=${KVARTS_BIN:-$SRC/target/release}; [ -x "$BIN/kvarts-configd" ] || BIN=$REPO/target/release
[ -x "$BIN/kvarts-configd" ] || { echo "shoot.sh: no binaries, run: nice -n19 cargo build --release -j2" >&2; exit 1; }
find "$BIN" -maxdepth 1 -name 'kvarts-*' -type f -executable -exec cp -t "$W/bin" {} +
ln -s "$W/bin" "$W/root/target/release"

# the tree the dev script sees: links, and its own copy of the scripts
for f in "$SRC"/*; do case ${f##*/} in scripts|target|shell|packages) ;; *) ln -s "$f" "$W/root/" ;; esac; done
# the QML is copied too: edits made in the tree during a run do not reach it, and the patches below stay here
cp -a "$SRC/shell" "$SRC/packages" "$W/root/"
cp -a "$SRC/scripts" "$W/root/scripts"
# as installed, notifications live in the launcher's process; a second one would draw every popup twice
# and its log prefixes are not to sit in a buffer: the hook reads the log
sed -i 's/for slot in panel launcher notifications wallpaper/for slot in panel launcher wallpaper/; s/| sed "s/| sed -u "s/' "$W/root/scripts/kvarts-dev"

echo "building the helpers…"
gcc -O2 -shared -fPIC "$HERE/fakeclock.c" -o "$W/fakeclock.so"
g++ -std=c++20 -O1 -fPIC "$HERE/qtsample.cpp" -o "$W/qtsample" $(pkg-config --cflags --libs Qt6Widgets)
"$SRC/qt/style/build.sh" "$W/plugins" >"$W/build.log" 2>&1 || echo "warning: the Qt style did not build"
"$SRC/kwin/frame/build.sh" "$W/plugins" >>"$W/build.log" 2>&1 || echo "warning: the frame plugin did not build"
# real glass is never the same twice to the pixel (it bends what moves behind it): only for looking, not for comparing
[ -z "${KVARTS_LOOK_GLASS:-}" ] || { "$SRC/kwin/glass/build.sh" "$W/plugins" && "$SRC/kwin/motion/build.sh" "$W/plugins"; } >>"$W/build.log" 2>&1 || echo "warning: the glass effects did not build"

# what session/install.sh would put into the home folder, the part the look needs
H=$W/home; D=$H/.local/share
mkdir -p "$D/kvarts" "$D/icons" "$D/fonts" "$H/.config/fontconfig/conf.d" "$H/.config/quickshell" "$H/.cache" "$H/.local/bin"
cp -a "$SRC/shell/qml" "$D/kvarts/qml"
cp -a "$SRC/packages" "$D/kvarts/builtin"
mkdir -p "$D/kvarts/builtin/rices"; cp -a "$SRC"/rices/. "$D/kvarts/builtin/rices/"
RICE=; [ -z "${KVARTS_LOOK_RICE:-}" ] || { RICE=$(basename "$KVARTS_LOOK_RICE"); mkdir -p "$D/kvarts/builtin/rices/$RICE"; cp -a "$KVARTS_LOOK_RICE/." "$D/kvarts/builtin/rices/$RICE/"; }
cp -a "$SRC/shell/deco" "$D/kvarts/deco"
cp -a "$SRC/gtk" "$D/kvarts/gtk"
cp -a "$SRC/themes" "$D/kvarts/themes"
cp -a "$SRC/kwin/kit" "$D/kvarts/kwin-kit"
cp "$SRC/slots.toml" "$D/kvarts/slots.toml"
cp -a "$SRC/cursors/kvarts" "$D/icons/kvarts"
cp -a "$SRC/fonts" "$D/fonts/kvarts"
cp "$SRC/session/fontconfig-kvarts.conf" "$H/.config/fontconfig/conf.d/60-kvarts.conf"
cp "$SRC"/scripts/kvarts-* "$H/.local/bin/"
mkdir -p "$H/.local/lib/kvarts"; ln -s "$W/plugins" "$H/.local/lib/kvarts/plugins"   # where kvarts-wmdeco looks for the frame plugin
# changes to the throwaway copies only, never to the tree:
# the shelf and notifications are kept out of screen captures by their window type
find "$D/kvarts" "$W/root/shell" "$W/root/packages" -name '*.qml' \
  -exec sed -i 's/WlrLayershell.namespace: "utility"/WlrLayershell.namespace: "kvarts-look"/' {} +
# the volume indicator needs a sound server, which the sandbox does not have: ask for it by hand
python3 - "$D/kvarts/qml/Kvarts/Osd.qml" "$W/root/shell/qml/Kvarts/Osd.qml" <<'PY'
import sys
for p in sys.argv[1:]:
    t = open(p).read().rstrip()
    assert t.endswith("}")
    t = t[:-1] + '''    IpcHandler { target: "looktest"; function volume(): void { root.show("volume", "audio-volume-high-symbolic", "55 %", 0.55) } }
}
'''
    open(p, "w").write(t.replace("import Quickshell\n", "import Quickshell\nimport Quickshell.Io\n", 1))
PY

cat > "$W/config/profiles/default/config.toml" <<CFG
[anim]
enabled = false
[locale]
lang = "en"
[wallpaper]
path = "$D/kvarts/builtin/wallpapers/Sheet.jpg"
transition = "none"
CFG
[ -z "$RICE" ] || { sed -i '/^\[wallpaper\]/,$d' "$W/config/profiles/default/config.toml"
  printf '[wallpaper]\ntransition = "none"\n[rice]\nname = "%s"\n' "$RICE" >> "$W/config/profiles/default/config.toml"; }
printf '[KDE]\nAnimationDurationFactor=0\n' > "$H/.config/kdeglobals"

# files the file manager shows: fixed names, sizes and dates
F=$H/Documents/Sample; mkdir -p "$F/Projects" "$F/Pictures" "$F/Music"
printf 'Kvarts look test.\n%.0s' {1..40} > "$F/notes.txt"
printf '# Title\n' > "$F/readme.md"
head -c 250000 /dev/zero > "$F/archive.zip"
cp "$SRC/packages/wallpapers/Orbits.jpg" "$F/orbits.jpg"
find "$F" -exec touch -h -d '2026-03-01 12:00:00 UTC' {} +

# the fonts of the theme, for programs of others: see scenes.sh
T=$SRC/themes/default.toml; [ ! -f "$D/kvarts/builtin/rices/${RICE:-kvarts}/theme.toml" ] || T=$D/kvarts/builtin/rices/${RICE:-kvarts}/theme.toml
font() { sed -n "/^\[fonts\]/,/^\[/s/^$1 *= *\"\(.*\)\".*/\1/p" "$T"; }

echo "starting the hidden session…"
"$SRC/scripts/kvarts-sandbox" env -i \
  HOME="$H" PATH="$H/.local/bin:/usr/bin" XDG_RUNTIME_DIR="$RUN" USER=user LOGNAME=user LANG=en_US.UTF-8 TZ=UTC \
  SHELL=/bin/sh KVARTS_SANDBOXED=1 XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland XDG_MENU_PREFIX=plasma- \
  XDG_CONFIG_HOME="$H/.config" XDG_DATA_HOME="$D" XDG_CACHE_HOME="$H/.cache" \
  QS_DISABLE_CRASH_HANDLER=1 QT_PLUGIN_PATH="$W/plugins" KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 \
  LD_PRELOAD="$W/fakeclock.so" KVARTS_LOOK_EPOCH="$(date -u -d '2026-03-10 10:08:00' +%s)" \
  KVARTS_DEV_NAME=$NAME KVARTS_CONFIG_DIR="$W/config" KVARTS_DEV_HOOK="${KVARTS_LOOK_HOOK:-$HERE/scenes.sh}" \
  LOOK_HERE="$HERE" LOOK_FONT="$(font ui)" LOOK_MONO="$(font mono)" LOOK_W="$W" LOOK_OUT="$OUT" LOOK_ONLY="${KVARTS_LOOK_ONLY:-}" KVARTS_LOOK_THROUGH="${KVARTS_LOOK_THROUGH:-}" KVARTS_LOOK_GLASS="${KVARTS_LOOK_GLASS:-}" \
  LOOK_MEASURE="${KVARTS_LOOK_MEASURE:+$W/measure.txt}" \
  "$W/root/scripts/kvarts-dev" virtual >"$W/session.log" 2>&1 7>&- || true

[ -z "${KVARTS_LOOK_MEASURE:-}" ] || cp "$W/measure.txt" "$KVARTS_LOOK_MEASURE"
cp "$W/session.log" "$OUT/session.log"
grep -E '^(shot|SKIPPED|MISSING|UNSTABLE|CRASH|scenes)' "$W/result.txt" || { echo "shoot.sh: the session gave no result, see $OUT/session.log" >&2; exit 1; }
! grep -qE '^(MISSING|UNSTABLE|CRASH)' "$W/result.txt"
