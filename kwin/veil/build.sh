#!/bin/sh
# Builds the KWin hidden-window shapes effect: build.sh OUT_DIR → OUT_DIR/kwin/effects/plugins/kvartsveil.so
# Also run before KWin starts (kvarts-kwin.service): an effect only loads into the KWin it was built for.
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}
SO=$OUT/kwin/effects/plugins/kvartsveil.so; B=$OUT/.build-veil
# share.h: beside this folder in the source tree and where it is installed
MOTION=${HERE%/*}/motion; [ -f "$MOTION/share.h" ] || MOTION=${HERE%/*}/kwin-motion
want="$(cat "$HERE/kvarts-veil.cpp" "$HERE/metadata.json" "$MOTION/share.h" | sha256sum) $(stat -L -c '%n %Y %s' /usr/lib/libkwin.so* /usr/lib/libQt6Core.so* 2>/dev/null)"
if [ -f "$SO" ] && [ "$(cat "$SO.built-for" 2>/dev/null)" = "$want" ]; then exit 0; fi

build() {
  MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
  [ -n "$MOC" ] || return 1
  Q=$(pkg-config --cflags Qt6Core Qt6Gui Qt6Widgets Qt6Quick Qt6DBus epoxy libdrm wayland-server xcb) || return 1
  I="-I/usr/include/kwin -I/usr/include/KF6"
  for m in KCoreAddons KConfig KConfigCore KConfigGui KWindowSystem; do I="$I -I/usr/include/KF6/$m"; done
  # shellcheck disable=SC2086  # the flag lists are meant to split
  "$MOC" -I"$MOTION" $I $(echo "$Q" | tr ' ' '\n' | grep '^-I') "$HERE/kvarts-veil.cpp" -o "$B/kvarts-veil.moc" &&
  g++ -std=c++23 -O2 -fPIC -shared -Wl,--no-undefined -I"$B" -I"$HERE" -I"$MOTION" $I $Q "$HERE/kvarts-veil.cpp" -o "$B/kvartsveil.so" \
    -lkwin $(pkg-config --libs Qt6Core Qt6Gui Qt6Widgets epoxy) -lKF6CoreAddons
}
mkdir -p "$B" "$(dirname "$SO")"
if build; then
  mv -f "$B/kvartsveil.so" "$SO"   # a rename: a running KWin has the old file mapped
  echo "$want" > "$SO.built-for"; rm -rf "$B"
else
  rm -rf "$B" "$SO" "$SO.built-for"
  exit 1
fi
