#!/bin/sh
# Builds the KWin frame plugin without CMake: build.sh OUT_DIR  → OUT_DIR/org.kde.kdecoration3/org.kvarts.decoration.so
# Needs g++ and the headers that come with kwin's own dependencies (qt6-base, kdecoration, kcoreaddons).
set -e
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}; B=$OUT/.build
SO=$OUT/org.kde.kdecoration3/org.kvarts.decoration.so
# also run before KWin starts (kvarts-kwin.service): built again only when the source or the libraries changed
want="$(cat "$HERE/kvarts-frame.cpp" "$HERE/org.kvarts.decoration.json" "$HERE/build.sh" | sha256sum) $(stat -L -c '%n %Y %s' /usr/lib/libkdecorations3.so* /usr/lib/libQt6Core.so* /usr/lib/libQt6Gui.so* 2>/dev/null || true)"
if [ -f "$SO" ] && [ "$(cat "$SO.built-for" 2>/dev/null)" = "$want" ]; then exit 0; fi
mkdir -p "$B" "$OUT/org.kde.kdecoration3"
MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
[ -n "$MOC" ] || { echo "kvarts-frame: Qt's moc not found" >&2; exit 1; }
CFLAGS="$(pkg-config --cflags Qt6Core Qt6Gui) -I/usr/include/KDecoration3 -I/usr/include/KF6/KCoreAddons"
"$MOC" $CFLAGS "$HERE/kvarts-frame.cpp" -o "$B/kvarts-frame.moc"
g++ -std=c++20 -O2 -fPIC -shared -DQT_NO_KEYWORDS -I"$B" -I"$HERE" $CFLAGS "$HERE/kvarts-frame.cpp" \
    -o "$B/org.kvarts.decoration.so" \
    $(pkg-config --libs Qt6Core Qt6Gui) -lkdecorations3 -lKF6CoreAddons
# a rename, not an overwrite: a running KWin has the old file mapped
mv -f "$B/org.kvarts.decoration.so" "$OUT/org.kde.kdecoration3/org.kvarts.decoration.so"
echo "$want" > "$SO.built-for"; rm -rf "$B"
