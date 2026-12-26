#!/bin/bash
# Installs or updates Kvarts on Arch Linux and its relatives (CachyOS, EndeavourOS, …) with one command:
#   curl -fsSL https://raw.githubusercontent.com/ZloyRadetski/kvarts/main/install.sh | bash
# or, from a copy of the repository: ./install.sh
#
#   --yes      do not ask before installing packages
#   --check    only say which packages are missing
#
# It installs the missing packages (packaging/arch/packages.sh, official repositories only), builds Kvarts as you, puts
# it into your home folder and the session entry into /usr. It enables no system service and removes nothing.
# KVARTS_SRC=DIR keeps the sources elsewhere than ~/.local/src/kvarts; KVARTS_REPO=URL takes them from a fork.
set -euo pipefail

say() { printf '\033[1m· %s\033[0m\n' "$*"; }
die() { printf '\033[31m× %s\033[0m\n' "$*" >&2; exit 1; }

# pacman, sudo and the question need the keyboard: with `curl | bash` standard input is this script
tty_run() { if { : </dev/tty; } 2>/dev/null; then "$@" </dev/tty; else "$@"; fi; }

# missing NAME…: those neither installed nor provided by something installed (rustup counts as rust)
missing() { pacman -T "$@" || true; }

add_packages() {
  local -a ask=()
  [ -z "$YES" ] || ask=(--noconfirm)
  tty_run sudo pacman -S --needed "${ask[@]}" "$@" ||
    die "pacman did not install the packages. If it could not find or download some, update the system first (sudo pacman -Syu) and run this again."
}

# the folder of this script when it lies in a copy of the repository, else nothing (`curl | bash`)
own_copy() {
  local f=${BASH_SOURCE[0]:-} d
  [ -n "$f" ] && [ -f "$f" ] || return 0
  d=$(cd "$(dirname "$f")" && pwd)
  [ ! -f "$d/session/install.sh" ] || echo "$d"
}

fetch() {
  [ -n "$(command -v git)" ] || { say "Installing git"; add_packages git; }
  if [ -d "$SRC/.git" ]; then
    say "Updating the sources in $SRC"
    git -C "$SRC" pull --ff-only || die "$SRC has changes of its own. Update it by hand, then run $SRC/install.sh."
  elif [ -e "$SRC" ]; then
    die "$SRC exists and is not a copy of Kvarts. Choose another folder: KVARTS_SRC=…"
  else
    say "Downloading the sources to $SRC"
    mkdir -p "$(dirname "$SRC")"
    git clone --depth 1 "$REPO" "$SRC"
  fi
}

main() {
  YES='' CHECK=''
  SRC=${KVARTS_SRC:-$HOME/.local/src/kvarts}
  REPO=${KVARTS_REPO:-https://github.com/ZloyRadetski/kvarts.git}
  local a root p name
  local -a need=() more=()
  for a in "$@"; do case $a in
    --yes|-y) YES=1;;
    --check) CHECK=1;;
    *) die "unknown option: $a (there are --yes and --check)";;
  esac; done

  [ "$(id -u)" != 0 ] || die "Run this as yourself, not as root: Kvarts is installed for one user. It asks for the password when it needs it."
  [ -n "$(command -v pacman)" ] || die "This needs Arch Linux or a relative of it: there is no pacman here."
  [ "$(uname -m)" = x86_64 ] || die "Only x86_64 is supported."
  [ -n "$CHECK" ] || [ -n "$(command -v sudo)" ] || die "sudo is needed to install packages."

  root=$(own_copy)
  if [ -z "$root" ]; then
    fetch
    exec "$SRC/install.sh" "$@"   # the script and the package list of one version
  fi

  . "$root/packaging/arch/packages.sh"
  mapfile -t need < <(missing "${needed[@]}" "${build[@]}")
  if [ -n "$CHECK" ]; then
    [ ${#need[@]} -gt 0 ] || { say "Nothing is missing"; exit 0; }
    printf '%s\n' "${need[@]}"; exit 1
  fi
  if [ ${#need[@]} -gt 0 ]; then
    say "Installing ${#need[@]} missing packages"
    add_packages "${need[@]}"
  fi
  # rustup without a toolchain has a cargo that only prints an error
  cargo --version >/dev/null 2>&1 || { [ -n "$(command -v rustup)" ] && rustup default stable; } || die "cargo does not work"

  say "Building Kvarts: this takes some minutes"
  ELEVATE=sudo tty_run "$root/session/install.sh"

  for p in "${optional[@]}"; do
    name=${p%%:*}
    [ -z "$(missing "$name")" ] || more+=("  $name:${p#*:}")
  done
  if [ ${#more[@]} -gt 0 ]; then
    echo; say "You can add, with sudo pacman -S:"
    printf '%s\n' "${more[@]}"
  fi
  if [ ! -e /etc/systemd/system/display-manager.service ]; then
    echo; say "No login screen is switched on here. Log in on a text console and run: kvarts-session"
  fi
  echo; say "Done. To update later, run the same command again."
}

# the last line, so that half a download does nothing
main "$@"
