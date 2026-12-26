#!/bin/sh
# Builds the Kvarts widget style without CMake: build.sh OUT_DIR  → OUT_DIR/styles/kvartsui.so
set -e
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:?output dir}; B=$OUT/.build-style
SO=$OUT/styles/kvartsui.so
# also run before KWin starts (kvarts-kwin.service): built again only when the source or the libraries changed
want="$(cat "$HERE/kvarts-style.cpp" "$HERE/kvarts-style.json" "$HERE/build.sh" | sha256sum) $(stat -L -c '%n %Y %s' /usr/lib/libQt6Core.so* /usr/lib/libQt6Gui.so* 2>/dev/null || true)"
if [ -f "$SO" ] && [ "$(cat "$SO.built-for" 2>/dev/null)" = "$want" ]; then exit 0; fi
mkdir -p "$B" "$OUT/styles"
MOC=$(for m in /usr/lib/qt6/moc /usr/lib/qt6/libexec/moc /usr/lib64/qt6/libexec/moc; do [ -x "$m" ] && { echo "$m"; break; }; done)
[ -n "$MOC" ] || { echo "kvarts-style: Qt's moc not found" >&2; exit 1; }
CFLAGS=$(pkg-config --cflags Qt6Widgets)
"$MOC" $CFLAGS "$HERE/kvarts-style.cpp" -o "$B/kvarts-style.moc"
g++ -std=c++20 -O2 -fPIC -shared -I"$B" -I"$HERE" $CFLAGS "$HERE/kvarts-style.cpp" -o "$B/kvartsui.so" $(pkg-config --libs Qt6Widgets)
# a rename, not an overwrite: running programs have the old file mapped
mv -f "$B/kvartsui.so" "$OUT/styles/kvartsui.so"
echo "$want" > "$SO.built-for"; rm -rf "$B"
