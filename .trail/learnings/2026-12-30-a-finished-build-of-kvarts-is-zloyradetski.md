---
title: "A finished build of Kvarts is a folder that installs without cargo or git, and it is checked in an empty home"
author: ZloyRadetski
date: 2026-12-30
branch: architecture
cost: { minutes: 29, tokens: 213272 }
id: l-cdbbd1b7
scope: repo
status: active
src: agent
touches:
  - session/install.sh
  - crates/kvarts-config/src/fswatch.rs
---

## Decided
Building and installing are two steps, so that updates can install a ready build and go back to the previous one. The user chose: published builds are made by GitHub Actions, the user signs the checksums with an SSH key that never leaves their machine, updates are installed only by a button. The KWin, Qt and GTK plugins are always built on the computer they run on. A copy installed from the sources is only told about updates, never overwritten.
In the code: `session/build.sh --tree DIR`, `session/parts.sh` (list of programs and folders, version, release.toml), `session/install.sh`.
GitHub builds the archive and leaves a draft. The maintainer's machine checks where it was built, compares its files with the signed tag, signs the description and publishes. The secret key never reaches GitHub, so a break-in there cannot make an update that installs would accept. A spare key is trusted from the start, so losing the main one does not cut off existing installs.

The settings watcher now always renews its watches after a change settles, and reports only real changes. Before, when two nested folders were missing and appeared one after the other, the inner one was never noticed. That was the failing test on GitHub.

In the code: `packaging/release/kvarts-release`, `packaging/release/allowed_signers`, `.github/workflows/release.yml`, `docs/RELEASING.md`, `watch()` in `crates/kvarts-config/src/fswatch.rs`.

## Tried and ruled out
Signing in GitHub: a stolen account could then send out a fake update. An early channel that follows every commit: each would need a signature by hand, so it is pre-release versions instead.
Keeping the release tool with the other scripts: everything named `scripts/kvarts-*` is installed for every user.

Signing inside the build on GitHub: the key would have to be stored there.

## Watch out
A folder that a plugin's build reads must be listed in `tree` in `session/parts.sh`. The shared menu client was forgotten at first and the only sign was a warning during the install, because plugins that fail to build do not stop it.
To check a finished folder, install it into an empty HOME with KVARTS_NO_ROOT=1, stand-ins for systemctl, busctl, cargo and git in PATH and no session bus; otherwise it restarts the services of the real session.
release.toml is removed at the start of an install and written near its end: when it is missing, an install broke off.
Programs in the archive cannot be compared with the tag, only the other files can; for programs the proof is GitHub's build attestation.

The release was rehearsed with a stub `gh`, a stub build and temporary keys. The workflow itself has not run on GitHub yet.

`runner.temp` points to the wrong place inside container jobs, so the workflow packs into a folder of the workspace.
