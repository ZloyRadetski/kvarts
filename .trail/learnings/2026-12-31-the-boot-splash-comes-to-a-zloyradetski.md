---
title: "The boot splash comes to a known last picture before the login screen, which goes on from it in one movement"
author: ZloyRadetski
date: 2026-12-31
branch: architecture
cost: { minutes: 64, tokens: 684171 }
id: l-befd7196
scope: repo
status: active
src: agent
touches:
  - CHANGELOG.md
  - CHANGELOG.ru.md
  - packages/boot-splash/kvarts/assets.toml
  - packages/boot-splash/kvarts/i18n/ru.po
  - packages/boot-splash/kvarts/i18n/template.pot
  - packages/boot-splash/kvarts/kvarts.toml
  - packages/boot-splash/kvarts/mark-bottom.svg
  - packages/boot-splash/kvarts/mark-left.svg
  - packages/boot-splash/kvarts/mark-top.svg
  - packages/boot-splash/kvarts/preview.png
---

## Decided
The user chose the facets that move apart, with the progress line becoming the password line, over a mark that stays above the clock and over a last gleam of light. The splash is told to come to rest first (whole mark, full line), because nothing can move while the graphics card passes from the splash to the login screen (1 to 3 seconds) and a random frame there looks broken. The login screen draws the splash's own pictures by the same arithmetic, so the first frame is the same to the pixel.
In the code: `kvarts-greeter splash-hold` sends `plymouth update --status=kvarts-leave`; `splash_facts` reads the installed splash.script header; `FromSplash.qml` repeats the places of `splash.script`.
On the user's computer the first version showed no movement: a black screen and then the login screen. The login program looked for the saved frames before they were written, found none and took it for a login without a splash. Now it asks inside the login screen's KWin, and the curtain waits (1 second at most) for a sign that the frames are complete. The movement also waits 1.5 seconds when a monitor changes its mode or HDR, because the monitor goes dark meanwhile.
In the code: `splash_shown` in `scripts/kvarts-greeter`, `frame/done`, `WAIT` in the curtain, `settle` in the splash facts.
The monitor goes dark for about 3 s at any change of refresh rate or HDR (measured: 2968, 3393, 3022 ms), so the only way to a transition without blackness is one signal from the splash to the desktop. It is offered as a separate line of the boot menu, a trial that can be removed whole; the usual lines are not touched.
The colours are converted by the graphics card, not by the splash: a Plymouth script draws the same picture on every monitor, and only one of them is in HDR.
The first real boot of the trial line worked: HDR changed once before the splash, no blackness, so the user asked for it to be the default and to renew itself.
It is renewed by a hook of the boot menu tool, not by a pacman hook of ours: the same place covers a new kernel, a new driver, a new splash and a rebuild by hand.
A line that cannot be rebuilt is removed: the modules of its old kernel are gone from the disk, and without it the usual line is first again.
The user asked for the boot without a black screen in the anti-cheat mode too, and for AMD and Intel cards. Instead of a program that sets the monitors up before the splash, a library inside the splash program changes three of its calls. The first picture goes out in one step with mode, HDR and the colour table. The table is the one every driver has and KWin puts back by itself, so there is no code per card maker, and the second step that moved the table before the login screen is gone.
The anti-cheat kernel keeps its entry, parameters and signatures. Only its start image changes, which is built on the user's computer anyway.
Before the login screen the login service turns the console to text, and the kernel then puts its own refresh rate on the monitor. The usual kernel is told the rate by a parameter, the anti-cheat one cannot be. So the login service skips that one call, by a permission that is used up at once.
In the code: `early-screen/early-screen.c`, `early-screen/console.c`, `early-screen/mkinitcpio.conf`, `text_console` in `scripts/kvarts-greeter`, `/run/kvarts-greeter/keep-picture`.
The user wanted both screens built again without typing commands after the monitor settings change. It runs by itself
once the settings have rested longer than the trial in Settings, and asks the password once for both.

## Tried and ruled out
Showing the password field while the line comes down: the line struck through the name and two lines were seen. The field waits until the line has landed, except when a key is pressed.
Reading the splash settings from the user's settings: the installed splash may be older than them, so only the installed one is believed.
Checking the login screen's parts one by one, each with ready data: every check passed and the real boot failed. Only a run of the whole path with frames that come 0.7 seconds late shows the mistake.
Saving the frames before the login program starts: safe, but every boot becomes longer.
- A longer pause before the animation: it only waits the darkness out.
- The table in the CRTC's gamma from the start: Plymouth resets that gamma at its first frame.
- Leaving the table in the plane: KWin does not know that property and never resets it, the whole session would be wrong.
- Naming the default line in the menu file: its checksum is stored in the boot loader, an edit past the tool can stop the boot, and a name that is gone switches the automatic start off.
- Renewing without a password after a monitor change: it would let any program of the user change what boots.
- The colour table in NVIDIA's own plane property: only that driver has it and KWin never resets it.
- The plane colour pipeline: too new, not in every kernel and driver.
- A parameter for the anti-cheat kernel: its command line is part of what the anti-cheat accepts.
- Skipping the text console always: a text login after a failed login screen would be invisible.
No password at all: the root step installs files that come from the user's home folder, so it would give root to any
program of the user.

## Watch out
Plymouth measures by the largest monitor and uses that size on all of them; the login screen must do so too.
Both `kvarts-splash apply` and `kvarts-greeter apply` are needed. With an older splash the login screen just appears.
The splash script can be run without root: load Plymouth's script.so with ctypes, call its parse and refresh functions with an empty display list, and read the script's globals.
The 1.5 seconds is a guess about how long a monitor stays dark; no program can measure it. After a boot, /run/kvarts-greeter/greeter/splash.json tells what the login screen went on from.
The splash draws at about half speed on two large monitors, so ten steps need up to 0.4 seconds.
In a hidden run of the greeter that takes a picture and quits, the login screen starts a second time without a splash and overwrites the picture: allow one start only.
- The HDR metadata must be the very bytes KWin sends; they are read from the running desktop.
- The NVIDIA driver appears about 2.3 s after the kernel, after the initramfs has already begun to hand over to the disk.
- NOT yet seen at a real boot when this was written; only the principle was tested on the console.
In the code: early-screen/, `kvarts-splash trial on|off`, `early_screen()` in scripts/kvarts-greeter, docs/ARCHITECTURE.md.
- Inside the hook the menu tool must be called without its lock and hooks, or it waits for itself.
- A menu that remembers the last chosen line ignores the default.
- Brightness is not compared: it changes with every move of the slider and darkens nothing.
In the code: `early-screen/renew`, `scripts/kvarts-splash` (`first_in_menu`, `trial_check`), `BOOT_ORDER` in /etc/default/limine.
- Installing order on a computer with the older trial: first `kvarts-splash trial default`, then `kvarts-greeter apply`. The other way round leaves wrong colours, because the old splash image needs the step that is gone.
- Virtual cards have no HDR property. Mode, table and fallback were tested in a virtual machine; HDR on real AMD and Intel cards and the anti-cheat's own opinion were not.
- Whatever fails is left to the splash program: then the monitor goes dark as before, but the boot goes on.
Brightness and HDR do not count for the login screen, it takes them by itself. A refused password must not be asked
again for the same settings. In the code: `scripts/kvarts-splash` (`trial_check`, `renew_when_rested`); SETTLE must stay
above the trial time in kvarts-settings.
