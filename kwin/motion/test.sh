#!/bin/sh
# Builds and runs the checks of the wobbly windows and the magic lamp (no KWin needed).
HERE=$(cd "$(dirname "$0")" && pwd); T=$(mktemp -d) || exit 1
trap 'rm -rf "$T"' EXIT
g++ -std=c++23 -O1 -Wall -Wextra -fsanitize=address,undefined "$HERE/test.cpp" -o "$T/test" && "$T/test"
