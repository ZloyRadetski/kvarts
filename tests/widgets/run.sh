#!/bin/sh
# Tests of the desktop widgets' own logic: each *.qml here loads one widget in quickshell, offscreen and with
# temporary folders, so nothing of the running session is touched. `tests/widgets/run.sh`
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d) && mkdir -m 700 "$tmp/run" || exit 1
trap 'rm -rf "$tmp"' EXIT
bad=0
for t in "$here"/*.qml; do
    out=$(env -i PATH="$PATH" HOME="$tmp" XDG_RUNTIME_DIR="$tmp/run" KVARTS_RUNTIME_DIR="$tmp/run" LANG=C.UTF-8 \
        KVARTS_SRC="$here/../.." QT_QPA_PLATFORM=offscreen QML_IMPORT_PATH="$here/../../shell/qml" timeout 30 quickshell -p "$t" 2>&1)
    echo "$out" | grep -E '(ok|FAIL) ' | sed 's/^.*qml[^:]*: //'
    echo "$out" | grep -q 'qml.*: ok ' && ! echo "$out" | grep -qE 'qml.*: FAIL|TypeError|ReferenceError' || { echo "FAILED: ${t##*/}"; bad=1; }
done
exit $bad
