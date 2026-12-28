# Look check

Screenshots of the shell in a hidden test session, to prove that a change does not alter the look.

    tests/look/shoot.sh /tmp/before          # on the old code
    tests/look/shoot.sh /tmp/after           # on the new code
    tests/look/compare.sh /tmp/before /tmp/after

Before installing, one command does it all in about a minute and compares with the reference pictures:

    tests/look/check.sh

`compare.sh` says per scene "identical" or how many pixels differ and where, draws the changed pixels in
`<after>/diff/`, and exits 1 on any difference. A run takes about two minutes and needs no window of its own.
The real session is not touched: everything runs in `scripts/kvarts-sandbox` with an empty home and settings.

- `KVARTS_ROOT`: shoot another copy of the sources. `KVARTS_BIN`: use these binaries (default `target/release`).
- `KVARTS_LOOK_ONLY="launcher files"`: only these scenes.
- `KVARTS_LOOK_THROUGH=liquid-glass`: choose this rice and go back before the first picture; nothing may be left of it.
- `KVARTS_LOOK_GLASS=1` (with `KVARTS_LOOK_RICE=rices/liquid-glass`): the real glass effect of KWin lies under the plates. For looking only.
- `KVARTS_LOOK_MEASURE=/path/file`: also write memory and time numbers there (see `BASELINE.md`).

Needs: bubblewrap, python with PyGObject and Pillow, gcc, g++, Qt 6 development files, wl-clipboard.

## What is frozen, and what is not

Frozen: the clock (`fakeclock.c`), animations, the wallpaper, the settings, the sample files.
A difference of one colour level in at most 500 pixels counts as identical: the graphics card rounds soft edges
differently from run to run. `masks.txt` lists the areas left out of the comparison, each with its reason.

The pictures still depend on this machine: screen size is fixed, but pinned programs, their icons, system fonts
and Qt, KWin and Quickshell versions show in them. So compare only pictures taken on one machine, close in time.

The reference pictures (1.7 MB; those of commit 42c57fd, before the rices, are beside them in `baseline-42c57fd`) are in `~/.cache/kvarts-look/baseline`. They are not in git:
they show this machine (pinned programs, screen and disk names, free space).

Not covered: the clipboard history (its window does not show in screenshots of the test session), the overview,
the lock screen and login screen, widgets on the desktop.

Changes that exist only in the throwaway copy: the shelf and the notifications may be captured, and the volume
indicator can be called by hand, because the sandbox has no sound.
