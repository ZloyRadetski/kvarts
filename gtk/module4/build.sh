#!/bin/sh
# Builds the GTK 4 menu module: build.sh OUT_DIR  → OUT_DIR/4.0.0/immodules/libkvarts-menu.so (GTK_PATH=OUT_DIR)
set -e
HERE=$(cd "$(dirname "$0")" && pwd); D=${1:?output dir}/4.0.0/immodules
mkdir -p "$D"
gcc -O2 -Wall -fPIC -shared -Wl,-z,nodelete $(pkg-config --cflags gtk4 gmodule-2.0) -I"$HERE/../../menu-client" "$HERE/kvarts-menu.c" -o "$D/.new.so" $(pkg-config --libs gtk4 gmodule-2.0)
mv -f "$D/.new.so" "$D/libkvarts-menu.so"
