---
title: "Settings pages: one page per thing a person can name, instead of merged pages"
author: ZloyRadetski
date: 2026-12-30
branch: architecture
id: l-ca0acf0d
scope: repo
status: active
src: agent
touches:
  - settings/00-groups.toml
  - crates/kvarts-settings/src/page_art.rs
---

## Decided
The user found the settings unintuitive, so the pages merged earlier were split again. A page is one thing a person can name: screen lock, login screen, boot splash, session menu and password window are five pages, not "Login & lock". How windows look (frames, with the look) is apart from how they behave (snapping, Alt+Tab, with the desktop). The grab-bag group "Personal data" became "Privacy & login" and "Tools".
No key changed its name, because the key is what keeps the user's values.
A setting looked for in two places is declared once and shown on the other page too, so there is one value and one place to change it.

## Tried and ruled out
- Few long pages holding several packages: their sections came in the order of package kinds, so the options of the lock screen, the login screen and the splash were mixed and nobody could tell which "Contents" was whose.
- A page for the taskbar applets made only of what the parts bring: it would be empty for a panel without parts, so it also holds the button that edits the panel.

## Watch out
- When an old page id becomes a real page again, take its alias away; a real page wins over an alias.
- A page needs a field of its own; one that only shows fields of others fails the test.
- A list of values has no row in Settings, so a section holding only a list is not seen.
- With eight groups the Roman numeral VIII needs a wider column in the sidebar.

In the code: `settings/*.toml` (`also`, `aliases`, `extends`), `Registry::resolve_page`, `crates/kvarts-config/tests/data.rs`, `TreeGroup` in `crates/kvarts-ui/ui/kit.slint`; panel parts say `extends = "applets"`, the lock screen package `extends = "lockscreen"`, the greeter `extends = "login"`.
