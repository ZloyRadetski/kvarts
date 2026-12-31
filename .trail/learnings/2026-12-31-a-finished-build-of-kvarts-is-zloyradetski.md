---
title: "A finished build of Kvarts is a folder that installs without cargo or git, and builds from the sources update by the same button"
author: ZloyRadetski
date: 2026-12-31
branch: architecture
cost: { minutes: 85, tokens: 179373 }
id: l-d38ad481
scope: repo
status: active
replaces: l-cdbbd1b7
src: agent
touches:
  - Cargo.lock
  - Cargo.toml
  - ".github/workflows/ci.yml"
  - CHANGELOG.md
  - CHANGELOG.ru.md
  - README.md
  - README.ru.md
  - crates/kvarts-config/src/disabled.rs
  - crates/kvarts-config/src/lib.rs
  - crates/kvarts-config/src/net.rs
---

## Decided
Building and installing are two steps, so that updates can install a ready build and go back to the previous one. The user chose: published builds are made by GitHub Actions, the user signs the checksums with an SSH key that never leaves their machine, updates are installed only by a button. The KWin, Qt and GTK plugins are always built on the computer they run on. A copy installed from the sources gets the same update button: the user objected to it being hidden, because the sources lie in a folder of their own that an update never touches. The installer keeps a copy of such a build too, so going back works from the very first update.
In the code: `session/build.sh --tree DIR`, `session/parts.sh` (list of programs and folders, version, release.toml), `session/install.sh`.
GitHub builds the archive and leaves a draft. The maintainer's machine checks where it was built, compares its files with the signed tag, signs the description and publishes. The secret key never reaches GitHub, so a break-in there cannot make an update that installs would accept. A spare key is trusted from the start, so losing the main one does not cut off existing installs.

The settings watcher now always renews its watches after a change settles, and reports only real changes. Before, when two nested folders were missing and appeared one after the other, the inner one was never noticed. That was the failing test on GitHub.

In the code: `packaging/release/kvarts-release`, `packaging/release/allowed_signers`, `.github/workflows/release.yml`, `docs/RELEASING.md`, `watch()` in `crates/kvarts-config/src/fswatch.rs`.
While the pointer is inside the Files window, the window draws the drag itself, and no other window hears of it. A shelf lying over the window (always so with a big or maximised one) therefore got nothing. The drag is now given to the system near the shelf too, not only when it leaves the window.
In the code: `Shelf.area` (set by the shelf package), `Shelf.under(win, x, y)`, `Windows.placeOf(win)`, `FileScroll.qml`.
Files dropped back into the folder they came from stay as they are; without this a trip over the shelf left a second copy. Ctrl still copies.
The user wants updates only by a button. A daily user timer looks, a small program does the rest, and there is no daemon. The signed description carries the archive's checksum and what is new, so nothing shown or installed comes from an unsigned source. The password step comes first in an install: refusing it leaves everything as it was. After an install every part that ran before must run steadily, or the version before returns with its settings. Whether a new login is needed is found by comparing the parts the window manager loads, and by whether the window manager was started since.
In the code: `crates/kvarts-update`, `session/install.sh`, `docs/UPDATES.md`; `HELD` in `builds.rs` is the list of parts that need a login.
The user did not know that packages were missing when recording broke, so a missing package must be visible and fixable without a terminal. The daily check looks for missing packages on every kind of install, also one built from the sources, tells once per set of missing packages, and the Updates page has a button that installs them after the password. An update installs what the new version needs before it touches any file.
The page says whether a version applies at once or needs a new login, and offers the logout.

## Tried and ruled out
Signing in GitHub: a stolen account could then send out a fake update. An early channel that follows every commit: each would need a signature by hand, so it is pre-release versions instead.
Keeping the release tool with the other scripts: everything named `scripts/kvarts-*` is installed for every user.

Signing inside the build on GitHub: the key would have to be stored there.
Handing over exactly at the edge of the shelf: KWin tells the window under the pointer about a drag only at the next movement, so a pointer that stopped there was dropped on nothing. Hence the 48 pixels.
Overwriting an install made by a package: the updater only says so. Hiding the update button from builds made from the sources, for fear of losing changes: only the installed copy is replaced. Keeping two copies of the downloader: it is shared now (`kvarts_config::net`), and so is reading the installed version (`kvarts_config::release`).
- Refreshing the package lists before installing: on Arch new lists without an update of the whole system break things. When pacman no longer finds a version, the person is told to update the system first.
- Letting the switch for the daily look for versions also switch off the look for packages: that one asks nobody outside this computer.

## Watch out
A folder that a plugin's build reads must be listed in `tree` in `session/parts.sh`. The shared menu client was forgotten at first and the only sign was a warning during the install, because plugins that fail to build do not stop it.
To check a finished folder, install it into an empty HOME with KVARTS_NO_ROOT=1, stand-ins for systemctl, busctl, cargo and git in PATH and no session bus; otherwise it restarts the services of the real session.
release.toml is removed at the start of an install and written near its end: when it is missing, an install broke off.
Programs in the archive cannot be compared with the tag, only the other files can; for programs the proof is GitHub's build attestation.

The release was rehearsed with a stub `gh`, a stub build and temporary keys. The workflow itself has not run on GitHub yet.

`runner.temp` points to the wrong place inside container jobs, so the workflow packs into a folder of the workspace.
The list of windows is connected only when somebody first asks for it, and the answer comes too late for a drag under way; the shelf asks for it early.
Shaking to call the shelf works only during a system drag, so not for a file still inside the Files window. Files out of an archive never leave the window.
A test pointer that lets go at once shows failures that are only the slow hidden session; hold for about two seconds.
Bash turns `set -e` off inside `$(…)`: the installer went on after a failed step until the function set it again.
A new part that the window manager loads must be added to `HELD`, or people are not told to log in again.
The whole cycle can be rehearsed on a computer in use: bubblewrap with another folder bound over the home, no session bus, and stand-ins for `curl`, `systemctl`, `systemd-run`, `pkexec` and `pacman` first in PATH, with releases signed by a throwaway key.
- A settings page with one wrong field kind is skipped whole, with only a line in the log, and Settings opens another page instead. Look at the page once.
- The updater knows only the signing key it was built with: to rehearse an update, build it from a copy of the sources with a temporary key.

In the code: `crates/kvarts-update/src/packages.rs`, `wants()` in `packaging/arch/packages.sh`, `settings/86-updates.toml` (switches are `kind = "toggle"`), `packaging/release/allowed_signers`.
