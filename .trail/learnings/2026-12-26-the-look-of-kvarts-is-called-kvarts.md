---
title: "The look of Kvarts is called Facet; Lithic is the name of Ryoku's style and stays only where we credit it"
author: Kvarts
date: 2026-12-26
branch: architecture
cost: { minutes: 31, tokens: 367727 }
id: l-3fbef249
scope: repo
status: active
src: agent
touches:
  - CODE_OF_CONDUCT.md
  - CONTRIBUTING.md
  - LICENSE
  - README.md
  - README.ru.md
  - SECURITY.md
  - THIRD-PARTY.md
  - docs/ARCHITECTURE.md
  - docs/media/build.py
  - docs/media/demo.sh
---

## Decided
The user wanted an own name, since Lithic belongs to Ryoku, and chose Facet (in Russian «Грань»): the flat face of a crystal, for the cut corner; Kvarts means quartz.
In the code: the folder is docs/facet (was docs/lithic). Older learnings that say Lithic mean the same look.
The old history is not published, because a real monitor serial was in a document there and the history was not scanned in full. The branch main has one commit with the cleaned tree and no parents, because then nothing old can come along with a push.
Screenshots are taken in an isolated session with an invented user, home, host and files, because a real desktop shows its owner. The built-in wallpapers are drawn by our own script, because then their licence is ours.
In the code: docs/media/demo.sh, docs/media/demo_files.py, packages/wallpapers/build.py, docs/media/build.py (graphics of the README).

## Tried and ruled out
Cleave, Druse and Habit were offered and not chosen.
Pictures without masking the hardware: they showed monitor models, disk sizes and installed programs. Wallpapers from wallhaven: dropped because their licences are unknown.

## Watch out
The credit to Ryoku in docs/facet/README.md and THIRD-PARTY.md has to stay: the text was adapted from GPL-3.0 documents.
Never push the branches architecture, hig, master or worktree-agent-*, nor use git push --all or --mirror, because they carry the old history.
