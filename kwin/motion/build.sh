#!/bin/sh
# Builds the KWin effects of moving windows: build.sh OUT_DIR → OUT_DIR/kwin/effects/plugins/kvarts{jelly,lamp}.so
# Also run before KWin starts (kvarts-kwin.service): an effect only loads into the KWin it was built for.
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}
DIR=$OUT/kwin/effects/plugins
built_for=$(stat -L -c '%n %Y %s' /usr/lib/libkwin.so* /usr/lib/libQt6Core.so* 2>/dev/null)

compile() {   # name build-dir
  MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
  [ -n "$MOC" ] || return 1
  Q=$(pkg-config --cflags Qt6Core Qt6Gui Qt6Widgets Qt6Quick Qt6DBus epoxy libdrm wayland-server xcb) || return 1
  I="-I/usr/include/kwin -I/usr/include/KF6"
  for m in KCoreAddons KConfig KConfigCore KConfigGui KWindowSystem; do I="$I -I/usr/include/KF6/$m"; done
  # shellcheck disable=SC2086  # the flag lists are meant to split
  "$MOC" $I $(echo "$Q" | tr ' ' '\n' | grep '^-I') "$HERE/kvarts-$1.cpp" -o "$2/kvarts-$1.moc" &&
  g++ -std=c++23 -O2 -fPIC -shared -Wl,--no-undefined -I"$2" -I"$HERE" $I $Q "$HERE/kvarts-$1.cpp" -o "$2/kvarts$1.so" \
    -lkwin $(pkg-config --libs Qt6Core Qt6Gui Qt6DBus) -lKF6CoreAddons -lKF6ConfigCore
}
effect() {   # name header
  so=$DIR/kvarts$1.so; b=$OUT/.build-$1
  want="$(cat "$HERE/kvarts-$1.cpp" "$HERE/$2" "$HERE/share.h" "$HERE/$1.json" | sha256sum) $built_for"
  if [ -f "$so" ] && [ "$(cat "$so.built-for" 2>/dev/null)" = "$want" ]; then return 0; fi
  mkdir -p "$b"
  if compile "$1" "$b"; then
    mv -f "$b/kvarts$1.so" "$so"   # a rename: a running KWin has the old file mapped
    echo "$want" > "$so.built-for"; rm -rf "$b"
  else
    rm -rf "$b" "$so" "$so.built-for"   # kvarts-kwinfx takes KWin's own one then
    return 1
  fi
}
mkdir -p "$DIR"
effect jelly jelly.h & one=$!
effect lamp genie.h; two=$?
wait $one && [ $two = 0 ]
