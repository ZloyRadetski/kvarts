#!/bin/bash
# tests/look/check.sh [outdir]: does the look still match the reference? Run it before installing.
#   KVARTS_LOOK_NAME=look…  names of the sessions, for two checks at once
#   KVARTS_LOOK_BASE=<dir>  the reference pictures (default: ~/.cache/kvarts-look/baseline)
# Three hidden sessions side by side take a third of the scenes each, from a copy of the tree, so that it may be
# edited meanwhile. KVARTS_BIN and KVARTS_LOOK_RICE work as in shoot.sh. Exit status 1 on any difference.
set -u
HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../.." && pwd)
BASE=${KVARTS_LOOK_BASE:-$HOME/.cache/kvarts-look/baseline}
OUT=${1:-$HOME/.cache/kvarts-look/last}
[ -d "$BASE" ] || { echo "check.sh: no reference in $BASE; make one from a good tree: tests/look/shoot.sh $BASE" >&2; exit 2; }
T=$(mktemp -d "${XDG_RUNTIME_DIR:?}/kvarts-look-check.XXXXXX"); trap 'rm -rf "${T:?}"' EXIT
(cd "$REPO" && git ls-files -co --exclude-standard | grep -vE '^(\.trail|docs/media)/' | rsync -a --ignore-missing-args --files-from=- ./ "$T/tree/")
export KVARTS_ROOT=$T/tree KVARTS_BIN=${KVARTS_BIN:-$REPO/target/release}
run() { KVARTS_LOOK_NAME=${KVARTS_LOOK_NAME:-lookcheck}$1 KVARTS_LOOK_ONLY=$2 "$HERE/shoot.sh" "$T/$1" >"$T/$1.log" 2>&1 || { echo "part $1:"; tail -n 3 "$T/$1.log"; }; }
run 1 "taskbar clipboard shelf panel-menu panel-clock osd notification launcher session-menu files" &
run 2 "showcase-buttons showcase-rows showcase-shapes showcase-menus showcase-fonts settings-dock settings-colors" &
run 3 "taskmgr qt-sample window-frame gtk-sample snap-card" &
wait
mkdir -p "$OUT"; rm -rf "${OUT:?}/diff"; rm -f "$OUT"/*.png
for i in 1 2 3; do cp "$T/$i"/*.png "$OUT/"; done
N=${KVARTS_LOOK_NAME:-lookcheck}
for i in 1 2 3; do cp "$T/$i.log" "$OUT/part$i.log"; done
"$HERE/compare.sh" "$BASE" "$OUT" || { echo "the sessions are kept for a look: $XDG_RUNTIME_DIR/kvarts-$N{1,2,3}"; exit 1; }
# 150 MB of memory each
for i in 1 2 3; do rm -rf "${XDG_RUNTIME_DIR:?}/kvarts-$N$i"; done
