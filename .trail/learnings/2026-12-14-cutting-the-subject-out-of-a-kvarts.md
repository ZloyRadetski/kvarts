---
title: "Cutting the subject out of a wallpaper: the good model is heavy on memory, the light one is soft"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 11, tokens: 202577 }
id: l-74827e0b
scope: repo
status: active
src: agent
touches:
  - docs/WIDGETS.md
  - crates/kvarts-config/src/packages.rs
  - crates/kvarts-config/src/slots.rs
---

## Decided
Nothing chosen yet: the trade-off is the user's call. The cutout runs once per picture and the mask is cached.
To test a new package or slot without installing, point the hidden session at the repo: XDG_DATA_HOME to a scratch directory whose kvarts/builtin links to the repo's packages and whose kvarts/slots.toml links to the repo's slots file.

## Tried and ruled out
BiRefNet-lite: clearly the cleanest masks, about 5 s on CPU, but 12 GB peak RAM by default and 6.7 GB at best with the arena and memory pattern off. isnet-general-use: 0.4 s and 1.7 GB, visibly softer. isnet-anime: mostly useless on the project wallpapers.
Running the dev script as is: binaries and QML come from the repo, but `roots` finds packages in the installed copy, so new ones are missing.
A menu cannot be opened by a timer in a screenshot test: a popup with an input grab needs a real click.

## Watch out
All of them fail on abstract line art. GPU was not measured.
In the code: docs/WIDGETS.md
Seeded settings go in the profile's config.toml, not settings.toml. An item id named layer collides with the Item layer property and leaves the whole component blank.
In the code: `roots` in `crates/kvarts-config/src/packages.rs`, `resolve_all` in `crates/kvarts-config/src/slots.rs`, `scripts/kvarts-dev` virtual, KVARTS_DEV_HOOK, KVARTS_CONFIG_DIR
