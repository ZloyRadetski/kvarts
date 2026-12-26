#!/bin/sh
# Builds the Kvarts Qt platform theme without CMake: build.sh OUT_DIR  → OUT_DIR/platformthemes/libkvarts.so
set -e
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}; B=$OUT/.build-theme
SO=$OUT/platformthemes/libkvarts.so
# also run before KWin starts (kvarts-kwin.service): built again only when the source or the libraries changed
want="$(cat "$HERE/kvarts-theme.cpp" "$HERE/kvarts-theme.json" "$HERE/build.sh" | sha256sum) $(stat -L -c '%n %Y %s' /usr/lib/libQt6Core.so* /usr/lib/libQt6Gui.so* 2>/dev/null || true)"
if [ -f "$SO" ] && [ "$(cat "$SO.built-for" 2>/dev/null)" = "$want" ]; then exit 0; fi
mkdir -p "$B" "$OUT/platformthemes"
MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
[ -n "$MOC" ] || { echo "kvarts-theme: Qt's moc not found" >&2; exit 1; }
V=$(pkg-config --modversion Qt6Gui)
I=$(pkg-config --variable=includedir Qt6Gui)
CFLAGS="$(pkg-config --cflags Qt6Gui) -I$I/QtGui/$V -I$I/QtGui/$V/QtGui -I$I/QtCore/$V -I$I/QtCore/$V/QtCore"
"$MOC" $CFLAGS "$HERE/kvarts-theme.cpp" -o "$B/kvarts-theme.moc"
g++ -std=c++20 -O2 -fPIC -shared -I"$B" -I"$HERE" $CFLAGS "$HERE/kvarts-theme.cpp" -o "$B/libkvarts.so" $(pkg-config --libs Qt6Gui)
mv -f "$B/libkvarts.so" "$OUT/platformthemes/libkvarts.so"
echo "$want" > "$SO.built-for"; rm -rf "$B"
