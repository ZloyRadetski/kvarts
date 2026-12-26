---
title: "The password window names the asking program only from the process polkit reports, never from the request's words"
author: Kvarts
date: 2026-12-26
branch: worktree-agent-a3954cdb5f293ee11
cost: { minutes: 30, tokens: 255550 }
id: l-a3d5395f
scope: repo
status: active
src: agent
touches:
  - packages/boot-splash/ember/assets.toml
  - packages/boot-splash/ember/splash.script
  - packages/boot-splash/kvarts/assets.toml
  - packages/boot-splash/kvarts/splash.script
  - packages/polkit/README.md
  - packages/polkit/kvarts/Main.qml
  - packages/polkit/kvarts/i18n/ru.po
  - packages/polkit/kvarts/i18n/template.pot
  - Cargo.lock
  - crates/kvarts-authd/Cargo.toml
---

## Decided
The name and icon come from the running file of the process polkitd puts into the request details, and from .desktop files in system folders only. A file that is not root's and installed system-wide is shown by its whole path, with no icon. Script runners (shells, python and the like) never get an application's name.
The "subject" is believed only when the caller is a system account (system services, pkexec as root); an ordinary program is judged as itself, because it may name another of the user's processes as the subject.
In the code: crates/kvarts-authd/src/program.rs, AuthRequest.program* and .detail.

## Watch out
The name says which program file asks, not that it can be trusted: the same user can start an installed program with their own code inside it, or swap the program right after asking.
The disk password screen knows a wrong password only because the same question comes back after it was answered.
