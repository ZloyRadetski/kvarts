# What an installed Kvarts consists of: one list for session/build.sh, session/install.sh and the PKGBUILD.
# Sourced by bash; it only defines things.

# every program built by cargo (crates/*); session/build.sh refuses to go on if one is missing here
bins=(wmd notifyd sessiond authd searchd netd configd shelld ctl settings taskmgr deco i18n cutout clipd filed recordd
  record-engine spectrum equalizer update)

# what session/install.sh reads from the repository, next to the programs
tree=(cursors early-screen fonts gtk i18n kwin menu-client packages packaging qt restore rices scripts session settings shell themes
  slots.toml install.sh CHANGELOG.md CHANGELOG.ru.md LICENSE THIRD-PARTY.md)

# kvarts_version ROOT: the version, whose only home is the workspace's Cargo.toml
kvarts_version() { sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$1/Cargo.toml"; }

# release_info ROOT HOW: the text of release.toml, which says what is installed and who may update it.
# HOW: source (built here from a copy of the repository), release (a published build), pacman
release_info() {
  local commit='' date=''
  if [ -e "$1/.git" ]; then
    commit=$(git -C "$1" rev-parse HEAD 2>/dev/null) || commit=
    date=$(git -C "$1" log -1 --format=%cs 2>/dev/null) || date=
    # changes that are not committed: this is not the build of that commit
    [ -z "$commit" ] || [ -z "$(git -C "$1" status --porcelain --untracked-files=no 2>/dev/null)" ] || commit+=-dirty
  fi
  printf 'version = "%s"\ncommit = "%s"\ndate = "%s"\nhow = "%s"\n' "$(kvarts_version "$1")" "$commit" "$date" "$2"
}

# fill_tree ROOT DIR PROGRAMS HOW: puts a finished tree into the empty folder DIR; the programs come from the folder PROGRAMS.
fill_tree() {
  local p
  # the files git knows (and new ones it does not ignore), as they are now; not caches and leftovers
  (set -o pipefail; cd "$1" && git ls-files -z --cached --others --exclude-standard -- "${tree[@]}" |
    while IFS= read -r -d '' p; do [ ! -e "$p" ] && [ ! -L "$p" ] || printf '%s\0' "$p"; done |
    tar --null --no-recursion -T - -cf - | tar -xf - -C "$2") || return 1
  for p in "${tree[@]}"; do [ -e "$2/$p" ] || { echo "error: $p is missing from the tree" >&2; return 1; }; done
  mkdir "$2/bin" || return 1
  for p in "${bins[@]}"; do install -m755 "$3/kvarts-$p" "$2/bin/" || return 1; done
  release_info "$1" "$4" > "$2/release.toml"
}
