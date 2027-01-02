#!/bin/bash
# Installs or updates Kvarts on Arch Linux and its relatives (CachyOS, EndeavourOS, …) with one command:
#   curl -fsSL https://raw.githubusercontent.com/ZloyRadetski/kvarts/main/install.sh | bash
# or, from a copy of the repository: ./install.sh
#
#   --yes      do not ask before installing packages
#   --check    only say which packages are missing
#   --source   build Kvarts here from the newest sources, not the finished build of the last version
#   --minimal  do not install basic desktop applications (terminal, browser, viewers)
#   --no-boot  do not switch the login screen (greetd) and boot splash (Plymouth) to Kvarts
#
# It installs the missing packages (packaging/arch/packages.sh, official repositories only), puts Kvarts into your home
# folder and the session entry into /usr, enables NetworkManager (when no other network daemon is active) and bluetooth,
# and switches the boot splash (Plymouth) and login screen (greetd) to Kvarts. Started by curl it takes the
# last released version, checks its signature, and later updates it from Settings; a copy of the repository is built.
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

# download_release DIR: puts the last released version, checked, into the new folder DIR/VERSION and prints that path;
# nothing if there is no release yet. The same checks as in crates/kvarts-update, for a computer that has no Kvarts.
download_release() {
  set -e # a $(…) does not take it over from the script
  local get=(curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --connect-timeout 20)
  local at=https://github.com/ZloyRadetski/kvarts/releases latest v file sum
  # the address of the newest full version, which GitHub answers with
  latest=$("${get[@]}" -o /dev/null -w '%{url_effective}' "$at/latest") || die "GitHub could not be reached."
  v=${latest##*/v}
  [[ $latest == */tag/v* && $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || return 0
  W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
  "${get[@]}" --remote-name-all --output-dir "$W" "$at/download/v$v/kvarts-$v.toml" "$at/download/v$v/kvarts-$v.toml.sig" ||
    die "Kvarts $v has no signed description."
  # packaging/release/allowed_signers (a test compares them)
  cat > "$W/signers" <<'END'
# Who may publish Kvarts: the public halves of the release keys, the main one and the spare one (docs/RELEASING.md).
kvarts-release namespaces="git,kvarts-release" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJ2ZOk4M8AaZyXCv4Liapq+hO9kmSQOdqh7cHWQ+abyk kvarts-release
kvarts-release namespaces="git,kvarts-release" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDOb7DOrUtuMlYRl7X44N2lq+2o6G52k9Q+w5RwZ8RTY kvarts-release-spare
END
  ssh-keygen -Y verify -n kvarts-release -I kvarts-release -f "$W/signers" -s "$W/kvarts-$v.toml.sig" \
    < "$W/kvarts-$v.toml" >/dev/null 2>&1 || die "Kvarts $v is not signed by a key of Kvarts. Nothing was installed."
  file=kvarts-$v-x86_64.tar.zst
  sum=$(sed -n 's/^sha256 = "\([0-9a-f]\{64\}\)"$/\1/p' "$W/kvarts-$v.toml" | head -1)
  grep -qxF "version = \"$v\"" "$W/kvarts-$v.toml" && [ -n "$sum" ] || die "The description of Kvarts $v cannot be read."
  say "Downloading Kvarts $v" >&2
  "${get[@]}" -o "$W/$file" "$at/download/v$v/$file" || die "The download failed."
  sha256sum --status -c <<<"$sum  $W/$file" || die "The download is damaged. Nothing was installed."
  mkdir -p "$1"; mkdir "$W/new"
  tar --zstd --no-same-owner --no-same-permissions -xf "$W/$file" -C "$W/new"
  rm -rf "${1:?}/$v"; mv "$W/new/kvarts-$v" "$1/$v"
  echo "$1/$v"
}

# offer basic desktop apps (terminal, browser, editor, viewers) when a category has no app installed yet
install_basic_apps() {
  [ -z "$MINIMAL" ] || return 0
  [ "${#basic_apps[@]}" -gt 0 ] || return 0
  local -a want=() labels=()
  local entry pkg role candidates c found
  for entry in "${basic_apps[@]}"; do
    IFS=: read -r pkg role candidates <<<"$entry"
    found=''
    for c in $candidates; do
      if pacman -Qq "$c" >/dev/null 2>&1 || command -v "$c" >/dev/null 2>&1; then found=1; break; fi
    done
    if [ -z "$found" ]; then
      want+=("$pkg")
      labels+=("$pkg ($role)")
    fi
  done
  [ ${#want[@]} -gt 0 ] || return 0
  if [ -z "$YES" ] && { : </dev/tty; } 2>/dev/null; then
    say "Basic apps missing: ${labels[*]}"
    local ans=''
    printf '  Install them now? [Y/n] ' >/dev/tty
    read -r ans </dev/tty || true
    case $ans in [nN]*) return 0;; esac
  else
    say "Installing basic apps: ${labels[*]}"
  fi
  add_packages "${want[@]}"
}

main() {
  YES='' CHECK='' SOURCE='' MINIMAL='' NO_BOOT=''
  SRC=${KVARTS_SRC:-$HOME/.local/src/kvarts}
  REPO=${KVARTS_REPO:-https://github.com/ZloyRadetski/kvarts.git}
  local a root p name
  local -a need=() more=()
  for a in "$@"; do case $a in
    --yes|-y) YES=1;;
    --check) CHECK=1;;
    --source) SOURCE=1;;
    --minimal) MINIMAL=1;;
    --no-boot) NO_BOOT=1;;
    *) die "unknown option: $a (there are --yes, --check, --source, --minimal and --no-boot)";;
  esac; done

  [ "$(id -u)" != 0 ] || die "Run this as yourself, not as root: Kvarts is installed for one user. It asks for the password when it needs it."
  [ -n "$(command -v pacman)" ] || die "This needs Arch Linux or a relative of it: there is no pacman here."
  [ "$(uname -m)" = x86_64 ] || die "Only x86_64 is supported."
  [ -n "$CHECK" ] || [ -n "$(command -v sudo)" ] || die "sudo is needed to install packages."

  root=$(own_copy)
  if [ -z "$root" ] && [ -z "$SOURCE" ]; then
    # what the download itself needs; the rest is in the list of the version
    mapfile -t need < <(missing curl openssh tar zstd)
    [ ${#need[@]} -eq 0 ] || add_packages "${need[@]}"
    root=$(download_release "${XDG_STATE_HOME:-$HOME/.local/state}/kvarts/update/builds")
    [ -z "$root" ] || exec "$root/install.sh" "$@"
    say "There is no released version yet: building the sources"
  fi
  if [ -z "$root" ]; then
    fetch
    exec "$SRC/install.sh" "$@"   # the script and the package list of one version
  fi

  . "$root/packaging/arch/packages.sh"
  # a finished build needs no Rust; the plugins of KWin are built here in any case
  mapfile -t all < <(if [ -e "$root/release.toml" ]; then wants; else printf '%s\n' "${needed[@]}" "${build[@]}"; fi)
  mapfile -t need < <(missing "${all[@]}")
  if [ -n "$CHECK" ]; then
    [ ${#need[@]} -gt 0 ] || { say "Nothing is missing"; exit 0; }
    printf '%s\n' "${need[@]}"; exit 1
  fi
  if [ ${#need[@]} -gt 0 ]; then
    say "Installing ${#need[@]} missing packages"
    add_packages "${need[@]}"
  fi
  install_basic_apps
  if [ -e "$root/release.toml" ]; then
    say "Installing Kvarts: building the parts that belong to your KWin takes some minutes"
  else
    # rustup without a toolchain has a cargo that only prints an error
    cargo --version >/dev/null 2>&1 || { [ -n "$(command -v rustup)" ] && rustup default stable; } || die "cargo does not work"
    say "Building Kvarts: this takes some minutes"
  fi
  KVARTS_NO_BOOT="$NO_BOOT" ELEVATE=sudo tty_run "$root/session/install.sh"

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
  echo
  if [ -e "$root/release.toml" ]; then say "Done. Reboot to start with the Kvarts boot splash and login screen. To update later: kvarts-update apply"
  else say "Done. Reboot to start with the Kvarts boot splash and login screen. To update later, run the same command again."; fi
}

# the last line, so that half a download does nothing
main "$@"
