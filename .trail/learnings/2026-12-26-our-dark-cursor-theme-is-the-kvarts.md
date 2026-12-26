---
title: "Our dark cursor theme is the default; its arrow is now a notched dart after the user's sample, not a rounded kite"
author: Kvarts
date: 2026-12-26
branch: architecture
cost: { minutes: 3, tokens: 78239 }
id: l-c6e3e4bb
scope: repo
status: active
replaces: l-db88f13e
src: agent
touches:
  - cursors/build.py
  - themes/default.toml
  - settings/68-cursors.toml
  - session/install.sh
  - cursors/kvarts/cursors/col-resize
  - cursors/kvarts/cursors/ew-resize
  - cursors/kvarts/cursors/move
  - cursors/kvarts/cursors/nesw-resize
  - cursors/kvarts/cursors/ns-resize
  - cursors/kvarts/cursors/nwse-resize
---

## Decided
- On 2026-12-26 the user gave a picture of the arrow they want: left side vertical, right tip at about 45 degrees, the back notched inwards, small rounded corners, no tail. This replaces the short, well rounded kite. Only the shape was asked for, so the dark fill with a light edge stays.
- The same arrow is used in the cursors with a badge and in the background-work one.
- Still in force: our cursor is the default for everyone; compact macOS-like hands with three lines on the palm; the rainbow ball for waiting and for background work; the built theme is committed next to its generator, bitmaps for every program and vector files for the window manager.

In the code: `cursors/build.py` (`arrow()`) draws into `cursors/kvarts`; run it after any change (needs rsvg-convert and Pillow). Size 24 is drawn on a 32 px canvas, as in Breeze.
- The user asked for something more interesting than the usual double arrow for resizing in every direction. Claude chose the drawing; the user has not reacted to it yet.
- The heads repeat the notched main arrow, so the set looks like one family. The dot marks the point being held; for column and row borders a bar replaces it.
- The move cursor got the same look with four darts: "every direction" could mean it too, and the old heads would have stood out.

In the code: `dart()`, `DOT`, `double`, `split` in `cursors/build.py`.

## Tried and ruled out
- An elongated arrow, hands with long straight fingers, a blue ball for background work: the user turned each down. The rounded kite was accepted first, then replaced by the notched shape.
Compared by Claude on a preview, not turned down by the user:
- Darts with nothing between them: the held point is not marked.
- Darts joined by a thin line: close to the ordinary double arrow again.
- A slanted bar: it runs into the darts.
- A solid split diamond: the boldest one, offered to the user as an alternative.

## Watch out
- At login only values stored by the user or set by a global theme are applied; the default of a settings field alone never reaches the system. So the cursor is named in the global theme as well as in the field.
- Both ways of installing must ship the theme: the install script and the Arch package.
- A user who already chose a cursor keeps it.
- After installing new drawings under the same theme name, switch to another cursor and back, so that the window manager is told of a change; open programs may keep the old one until restarted.

In the code: `themes/default.toml` [settings.look], `settings/68-cursors.toml`, `scripts/kvarts-look cursor NAME SIZE`, `session/install.sh`, `packaging/arch/PKGBUILD`.
- Checked as pictures at large and real size on black and white, not on the live screen.
