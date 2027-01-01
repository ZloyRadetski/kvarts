# What is new

The versions of Kvarts, newest first. Changes that are not in a version yet stand under *Unreleased*; a release turns that
heading into `## [0.2.0] - 2027-01-15`. Write for the person who uses Kvarts, not for the one who reads the code.
The same list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md); both change together.

## [Unreleased]

## [0.2.0] - 2027-01-01

### New
- An equalizer: one for all the sound of the system
- Twelve more ways for the wallpaper to change, one of them a paper plane, and a random one every time
- Parallax with volume: the wallpaper moves by its depth
- The menus of the panel are drawn anew, and menus open with movement
- Holding a file over a tab of the file manager opens that tab
- The desktop opens out of the dark after the password
- Updates, with a page of their own in Settings: a new version is found and its signature checked, you install it when you
  like, you are told when a new login is needed, and you can go back
- Kvarts notices when a package it needs is missing, tells you, and installs it after your password

### Changed
- The boot splash is calm: a light passes over the mark, facet by facet, with a thin line of progress and no name under it;
  the login screen goes on from the same mark
- From the boot splash to the login screen in one movement: the mark lights up whole and the line fills, then the facets
  move apart, the clock comes up behind them, and the line becomes the one you type on. A key cuts it short
- For a try, with the Limine boot menu: `kvarts-splash trial on` adds a line to the boot menu where the splash already runs in
  the refresh rate and HDR of the login screen, so the monitor does not go dark between them. The CachyOS kernel for anti-cheats (EAC)
  gets the same without a line of its own. Meant for NVIDIA, AMD and Intel; HDR on AMD and Intel is not yet tried on a real
  card. `trial off` removes it
- `kvarts-splash trial default` makes that line start by itself. A new kernel renews it. If that fails, the line goes away and the usual one starts
- After a change of the monitor settings the login screen and the boot screen are renewed by themselves: you only give
  your password. Brightness does not count
- Settings have one page per thing, in the group where it is looked for
- A Kvarts built from the sources is updated by the same button, and can go back to that build
- Desktop widgets move by the window shortcuts only in the widget editor
- "About system" names the commit when Kvarts was built from the sources
- Less work in the background: hidden windows and covered widgets draw nothing, and the services wake less often
- The desktop comes up a little sooner after the login

### Fixed
- The highlight under the pointer no longer stays behind as extra outlines in the file manager and on the panel
- A file manager window showing tiles follows the mouse more evenly while you resize it, without the sharp stalls
- The search of the file manager is a button until you press it; the path gets the room
- Switching a tab in the file manager shows the files of that tab
- A window maximised while it still wobbles is no longer drawn bent and cut off
- A recording keeps its sound when the output device or a sound filter changes
- Choosing a value in an unfolding row of a menu works again
- The preview of a widget's settings works again
- A large folder shown as tiles stays quick and light on memory instead of stalling while scrolling
