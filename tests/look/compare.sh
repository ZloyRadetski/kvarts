#!/bin/sh
# tests/look/compare.sh <a> <b>: compare two folders made by shoot.sh, see compare.py
[ $# -ge 2 ] || { echo "usage: compare.sh <a> <b>" >&2; exit 2; }
exec python3 "$(dirname "$0")/compare.py" "$@"
