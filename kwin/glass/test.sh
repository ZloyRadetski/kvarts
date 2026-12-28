#!/bin/sh
# Builds and runs the checks of the shape of corners (no KWin and no graphics card needed): `cornered` is taken out of
# liquid.h and compiled as C++.
HERE=$(cd "$(dirname "$0")" && pwd); T=$(mktemp -d) || exit 1
trap 'rm -rf "$T"' EXIT
sed -n '/^\/\/ ---- corner shape/,/^\/\/ ---- end of corner shape/p' "$HERE/liquid.h" >"$T/cornered.inc"
g++ -std=c++23 -O1 -Wall -Wextra -fsanitize=address,undefined -I"$T" "$HERE/test.cpp" -o "$T/test" && "$T/test"
