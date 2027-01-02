# Updates

Kvarts looks for a new version once a day and tells you. It downloads and installs nothing until you say so.

**Settings → Updates** has a button for all of this, and the notification about a new version opens it. In a terminal:

```bash
kvarts-update check                    # look now; also shows what is new
kvarts-update apply                    # download, check and install the newest version
kvarts-update rollback                 # back to the version before
kvarts-update rollback --with-settings # and to the settings you had then
kvarts-update packages install         # the packages that Kvarts needs and this computer lacks
kvarts-update system                   # update the whole system and the Flatpak apps
kvarts-update status
```

A Kvarts built from the sources can be updated too: the finished build takes its place, and the folder with the sources is not
changed. `session/install.sh` keeps a copy of what it installs, so `rollback` works there as well; run it again to be back on
your own build. A Kvarts installed by pacman is updated by pacman; `kvarts-update` says so and does not touch it.

## What happens

1. **The release is found** at GitHub, over https. That daily request carries nothing about you or the computer, but GitHub
   sees its address, as any site does. `updates.check = false` in the settings stops it.
2. **Its description is checked** with `ssh-keygen` against the keys this Kvarts came with. They are not at GitHub
   ([RELEASING.md](RELEASING.md)). The description must name the version that was asked for, and an older version is refused.
3. **The archive is checked** by the size and SHA-256 in the description, unpacked beside the others, and its programs must
   find their libraries. Packages that the new version needs are installed first (see below).
4. **The settings are copied**, then the version's own `session/install.sh` runs. It asks for the password only when a system
   file changed, and before it changes anything: refuse, and all stays as it was.
5. **Everything has to run.** If a part of Kvarts that ran before does not run steadily within 45 seconds, the version before
   comes back by itself, with its settings.

Most changes are there at once: the shell restarts, your windows stay. The parts inside the window manager are loaded at login,
so after some updates you are asked to log out and in again. Once the version is downloaded, the page says beforehand which
of the two it will be.

## Packages

Kvarts needs some packages of the system ([packages.sh](../packaging/arch/packages.sh)); without one a function silently does
not work. The same daily timer looks whether all are there, also for a Kvarts built from the sources. If not, you get a
notification, and the page a button. It runs `pacman -S --needed` with their names, after your password.

It never refreshes the package lists by itself: on Arch, new lists without an update of the whole system break things. If pacman
no longer finds a version, you are told to update the system first. `updates.check = false` does not switch this look off, for
it asks nobody but pacman on this computer.

## The system and apps

The same page also updates the rest of the computer ([system.rs](../crates/kvarts-update/src/system.rs)). Kvarts' own
programs are parts of Kvarts and need nothing of this.

- The look is `checkupdates` (a list of its own, the one of the system stays as it is), `flatpak remote-ls --updates`, and
  `paru -Qua` or `yay -Qua` where one of them is installed. The daily timer does it too, and shows no notification.
- “Update all” (`kvarts-update system`) runs `pacman -Syu --noconfirm` after your password, then `flatpak update`. A question
  pacman would answer with “no” (a conflict) stops it, and a terminal has to finish the job.
- What is built from the AUR is only listed: its recipes are to be read before they run.
- When KWin or Qt were replaced, the page asks for a new login; after a new kernel or NVIDIA driver, for a restart.

## If the desktop does not come up

Press Ctrl+Alt+F3, log in and run `~/.local/bin/kvarts-update rollback`. The version before is on the disk; no network is needed.

## In the code

The program is `crates/kvarts-update`; there is no daemon, only `kvarts-update.timer`. It keeps its things in
`~/.local/state/kvarts/update`: `builds/` (this version and the one before), `settings/` (the copies), `state.json`,
`install.log`. `kvarts-update status --json` is what a window reads. The page is `crates/kvarts-settings/src/updates.rs`. `HELD` in `builds.rs` lists the parts that need a new login:
**a new part that KWin loads belongs there.**
