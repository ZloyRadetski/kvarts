# Kvarts

## Core philosophy
The system's main principles are **customization, security and speed**. Weigh every design decision against all three.

## Shared building blocks: no duplicate implementations
If a widget or any other part needs an element that does not exist yet (a file picker, for example):
- Tell the user about it explicitly; do not build it silently inside that one place.
- If it could even theoretically be useful elsewhere, propose an API for it, so the same thing is not
  implemented twice in different parts of the code.

## Visual language
Before drawing or restyling anything a person sees, read `docs/facet/look.md`, then the page of `docs/facet/` that fits
the task (`README.md` there says which). Use the parts of `Kvarts.Controls` / `kit.slint`; no colours, radii or font sizes
by hand, no Chinese or Japanese characters as ornament.

The look is Facet, the behaviour follows Apple's guidelines: read `docs/facet/behavior.md` too. Where the look makes a
thing hard to read, understand or press, the look gives way.

# Working rules: keep the context small

The whole history is re-sent on every request, so anything large that enters it is paid for many times.

## Screenshots
- Never read a screenshot at full resolution: always downscale or crop it first.
- Take one only when the look itself has to be checked. For state, use logs, D-Bus or command output.
- Downscale to 960 px wide before reading it: `ffmpeg -loglevel error -y -i shot.ppm -vf scale=960:-1 shot.png`.
  Crop instead when only one element matters (`-vf crop=w:h:x:y`), so small details stay readable.

## Code
- Find code with `trail ask` / `trail grep` / `trail skeleton`, not by dumping files with `cat`.
- Read only the lines needed (Read with `offset` and `limit`).

## Long output (build, VM, journal)
- Redirect to a file and show only what matters:
  `cargo build >build.log 2>&1 || grep -m20 -A8 '^error' build.log`
- Bound VM logs: `journalctl --user -u <unit> -n 40 --no-pager`.
