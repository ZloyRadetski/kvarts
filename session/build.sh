#!/bin/bash
# Builds Kvarts and installs nothing.
#   build.sh                      the programs, into target/release
#   build.sh --tree DIR [HOW]     and a finished tree in the new folder DIR: the programs (bin/), everything the install
#                                 reads, and release.toml. DIR/session/install.sh then installs it without cargo or git.
#                                 HOW (source or release; source by default) is explained in session/parts.sh
# The plugins of KWin, Qt and GTK are not built here: they fit only the versions of the computer they run on, so the
# install builds them.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/session/parts.sh"
OUT='' HOW=source
case ${1:-} in
  '') ;;
  --tree) OUT=${2:?a folder is needed}; HOW=${3:-source};;
  *) echo "unknown option: $1" >&2; exit 2;;
esac
case $HOW in source|release) ;; *) echo "HOW is source or release, not $HOW" >&2; exit 2;; esac
[ -z "$OUT" ] || [ ! -e "$OUT" ] || { echo "error: $OUT exists already" >&2; exit 1; }
[ ! -e "$ROOT/release.toml" ] || { echo "error: this is a finished tree, there is nothing to build" >&2; exit 1; }

# a finished tree is built from exactly the locked dependencies
cargo build --release --manifest-path "$ROOT/Cargo.toml" ${OUT:+--locked}
T=${CARGO_TARGET_DIR:-$ROOT/target}/release

# a new program that parts.sh does not know would be built and never installed
known=" ${bins[*]} "
for b in $(cargo metadata --no-deps --format-version 1 --manifest-path "$ROOT/Cargo.toml" |
  grep -oE '"kind":\["bin"\],"crate_types":\["bin"\],"name":"kvarts-[a-z0-9-]+"' | sed 's/.*"kvarts-//; s/"$//'); do
  [[ $known == *" $b "* ]] || { echo "error: kvarts-$b is not in session/parts.sh" >&2; exit 1; }
done
for b in "${bins[@]}"; do [ -x "$T/kvarts-$b" ] || { echo "error: kvarts-$b was not built" >&2; exit 1; }; done
[ -n "$OUT" ] || exit 0

# made next to its place and renamed at the end: DIR is either whole or not there
mkdir -p "$(dirname "$OUT")"
NEW=$(mktemp -d "$OUT.XXXXXX"); trap 'rm -rf "$NEW"' EXIT
chmod 755 "$NEW"
# the files git knows (and new ones it does not ignore), as they are now; not caches and leftovers
(cd "$ROOT" && git ls-files -z --cached --others --exclude-standard -- "${tree[@]}" |
  while IFS= read -r -d '' f; do [ ! -e "$f" ] && [ ! -L "$f" ] || printf '%s\0' "$f"; done |
  tar --null --no-recursion -T - -cf -) | tar -xf - -C "$NEW"
for p in "${tree[@]}"; do [ -e "$NEW/$p" ] || { echo "error: $p is missing from the tree" >&2; exit 1; }; done
mkdir "$NEW/bin"
for b in "${bins[@]}"; do install -m755 "$T/kvarts-$b" "$NEW/bin/"; done
release_info "$ROOT" "$HOW" > "$NEW/release.toml"
mv -T "$NEW" "$OUT"; trap - EXIT
echo "Kvarts $(kvarts_version "$ROOT") is in $OUT"
