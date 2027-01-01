# What is new

The versions of Kvarts, newest first. Changes that are not in a version yet stand under *Unreleased*; a release turns that
heading into `## [0.2.0] - 2027-01-15`. Write for the person who uses Kvarts, not for the one who reads the code.
The same list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md); both change together.

## [Unreleased]

## [0.2.1] - 2027-01-01

### New
- There is a wallpaper on the desktop from the first login: “Sheet”, until you choose another
- The icon on the Start button is larger by default: 40 instead of 22
- The keyboard takes up to four layouts instead of two, in any order
- The keys that switch the keyboard layout are set on the Keyboard page, and shortcuts can be two modifiers alone, like
  Alt+Shift
- A new standard look: charcoal with cut corners and the Onest letters, the Bibata cursor, a see-through panel close to
  the screen's edge, ink and spring animations, jelly windows that turn to glass while dragged, and three widgets on the
  desktop
- New keys: Super+Enter opens a terminal, Super+X closes a window, Super+Z minimizes it, F11 makes it full screen,
  Super+Page Up maximizes and Super+Backspace restores, Super+arrows snap to halves, Super+Tab shows all windows, Super+Q
  switches the look; Super+Shift+arrows move a window to another screen, Super+Ctrl+Shift+arrows to another desktop. A key
  you have set yourself stays, and so does a key a program already holds
- These act on the window under the pointer; Super with a double click maximizes it, and resizing with Super brings it
  to the front
- New defaults where you have chosen nothing: windows of the last session open again at login, notifications stand at the
  bottom, tapping a touchpad does not click, the layouts are Russian, English and Ukrainian, the last 5 minutes of the
  screen are always kept for a replay (about 1.4 GB of memory), and AyuGram, Firefox and Ghostty are hidden from screen
  shares, recordings and screenshots

### Fixed
- A changed keyboard layout list, and the key repeat delay and rate, work at once, without logging in again
- Super+D minimizes the windows of the screen under the pointer only
- The layout on the lock screen is English, as in the password window
- Super+D no longer hides the taskbar: the windows are minimized and a second press brings them back, and a
  notification or the launcher does not return them
- A style that parts the rows of a card now does so in an open pile of notifications too
- A tray icon of Discord no longer fills the system journal with warnings
- Installing a published version no longer stops halfway with an error about the missing `early-screen` folder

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
