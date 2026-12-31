# What is new

The versions of Kvarts, newest first. Changes that are not in a version yet stand under *Unreleased*; a release turns that
heading into `## [0.2.0] - 2027-01-15`. Write for the person who uses Kvarts, not for the one who reads the code.
The same list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md); both change together.

## [Unreleased]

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
- Settings have one page per thing, in the group where it is looked for
- A Kvarts built from the sources is updated by the same button, and can go back to that build
- Desktop widgets move by the window shortcuts only in the widget editor
- "About system" names the commit when Kvarts was built from the sources

### Fixed
- Switching a tab in the file manager shows the files of that tab
- A window maximised while it still wobbles is no longer drawn bent and cut off
- A recording keeps its sound when the output device or a sound filter changes
- Choosing a value in an unfolding row of a menu works again
