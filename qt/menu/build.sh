#!/bin/sh
# Builds the Qt menu library: build.sh OUT_DIR  → OUT_DIR/menus/libkvarts-menu-qt.so (loaded by the platform theme next to it)
set -e
HERE=$(cd "$(dirname "$0")" && pwd); D=${1:?output dir}/menus
mkdir -p "$D"
g++ -std=c++20 -O2 -Wall -fPIC -shared -I"$HERE/../../menu-client" $(pkg-config --cflags Qt6Widgets) "$HERE/kvarts-menu.cpp" -o "$D/.new.so" $(pkg-config --libs Qt6Widgets)
mv -f "$D/.new.so" "$D/libkvarts-menu-qt.so"
