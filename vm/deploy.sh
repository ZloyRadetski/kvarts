#!/bin/bash
# Make the test VM run exactly the current working tree: vm/deploy.sh
# build (host) -> rsync the repo -> copy binaries and scripts to ~/.local/bin -> user-level install.sh
# -> restart the kvarts user services -> print their state. Does not touch /usr (no pkexec).
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SSH_OPTS=(-i ~/vm/id_kvarts -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR)
vm() { ssh "${SSH_OPTS[@]}" kv@127.0.0.1 "$@"; }

cd "$ROOT"
cargo build --release
T=${CARGO_TARGET_DIR:-$ROOT/target}

# every binary crate of the workspace (new daemons are picked up without touching this script)
BINS=$(cargo metadata --no-deps --format-version 1 | python3 -c '
import json, sys
for p in json.load(sys.stdin)["packages"]:
    for t in p["targets"]:
        if "bin" in t["kind"] and t["name"].startswith("kvarts-"):
            print(t["name"])')

echo "== sync repo"
rsync -a --delete --exclude target --exclude .git --exclude '*.ppm' \
  -e "ssh ${SSH_OPTS[*]}" "$ROOT"/ kv@127.0.0.1:kvarts/

echo "== copy binaries and scripts"
vm 'mkdir -p ~/.local/bin'
# rsync writes a temp file and renames it, so binaries of running daemons are replaced safely
# shellcheck disable=SC2086
rsync -a --chmod=755 -e "ssh ${SSH_OPTS[*]}" $(for b in $BINS; do echo "$T/release/$b"; done) "$ROOT"/scripts/kvarts-* kv@127.0.0.1:.local/bin/

echo "== install (user level)"
vm 'KVARTS_PREBUILT=1 KVARTS_NO_ROOT=1 ~/kvarts/session/install.sh'

echo "== restart services"
# a fresh Settings window on the next launch
vm 'pkill -x kvarts-settings || true'
vm 'systemctl --user daemon-reload
# the daemons: every plain kvarts-*.service except the compositor, the one-shot helpers and the slot templates
units=$(systemctl --user list-unit-files "kvarts-*.service" --no-legend | awk "{print \$1}" | grep -v -e "@" -e kvarts-kwin -e kvarts-wayland-ready || true)
slots="kvarts-slot@panel.service kvarts-slot@launcher.service kvarts-slot@notifications.service kvarts-slot@wallpaper.service kvarts-slot@osd.service kvarts-slot@polkit.service kvarts-slot@session-menu.service kvarts-slot@clipboard.service kvarts-slot@file-picker.service"
# daemons first, the slots last (they connect to the daemons); an older install ran kvarts-shell.service instead
[ -n "$units" ] && systemctl --user restart $units
systemctl --user reset-failed "kvarts-slot@*" 2>/dev/null
systemctl --user restart $slots || true
sleep 2
for u in $units $slots; do printf "%-40s %s\n" "$u" "$(systemctl --user is-active "$u")"; done'
