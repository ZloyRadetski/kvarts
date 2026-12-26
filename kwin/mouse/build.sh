#!/bin/sh
# Builds the KWin mouse-shortcut effect: build.sh OUT_DIR → OUT_DIR/kwin/effects/plugins/kvartsmouse.so
# Also run before KWin starts (kvarts-kwin.service): an effect only loads into the KWin it was built for.
# It owns kwinrc's "modifier + button" bindings: off while the effect is there, KWin's own move/resize if not.
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}; BOOT=${2:-}
SO=$OUT/kwin/effects/plugins/kvartsmouse.so; B=$OUT/.build-mouse
k() { kwriteconfig6 --file kwinrc --group MouseBindings --key "$1" "$2"; }
native() {
  k CommandAllKey Meta; k CommandAll1 "$1"; k CommandAll2 Nothing; k CommandAll3 "$2"; k CommandAllWheel Nothing
  # before KWin starts, or in an install from a console, there is nobody to tell: that is no failure
  [ -n "$BOOT" ] || busctl --user call org.kde.KWin /KWin org.kde.KWin reconfigure >/dev/null 2>&1 || true
}
want="$(cat "$HERE/kvarts-mouse.cpp" "$HERE/metadata.json" | sha256sum) $(stat -L -c '%n %Y %s' /usr/lib/libkwin.so* /usr/lib/libQt6Core.so* 2>/dev/null)"
if [ -f "$SO" ] && [ "$(cat "$SO.built-for" 2>/dev/null)" = "$want" ]; then native Nothing Nothing; exit 0; fi

build() {
  MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
  [ -n "$MOC" ] || return 1
  Q=$(pkg-config --cflags Qt6Core Qt6Gui Qt6Widgets Qt6Quick Qt6DBus epoxy libdrm wayland-server xcb) || return 1
  I="-I/usr/include/kwin -I/usr/include/KF6"
  for m in KGlobalAccel KCoreAddons KConfig KConfigCore KConfigGui KWindowSystem; do I="$I -I/usr/include/KF6/$m"; done
  # shellcheck disable=SC2086  # the flag lists are meant to split
  "$MOC" $I $(echo "$Q" | tr ' ' '\n' | grep '^-I') "$HERE/kvarts-mouse.cpp" -o "$B/kvarts-mouse.moc" &&
  g++ -std=c++23 -O2 -fPIC -shared -Wl,--no-undefined -I"$B" -I"$HERE" $I $Q "$HERE/kvarts-mouse.cpp" -o "$B/kvartsmouse.so" \
    -lkwin $(pkg-config --libs Qt6Core Qt6Gui Qt6Widgets Qt6DBus) -lKF6CoreAddons -lKF6ConfigCore -lKF6GlobalAccel
}
mkdir -p "$B" "$(dirname "$SO")"
if build; then
  mv -f "$B/kvartsmouse.so" "$SO"   # a rename: a running KWin has the old file mapped
  echo "$want" > "$SO.built-for"; rm -rf "$B"; native Nothing Nothing
else
  rm -rf "$B" "$SO" "$SO.built-for"; native Move Resize
  exit 1
fi
