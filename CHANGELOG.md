# What is new

The versions of Kvarts, newest first. Changes that are not in a version yet stand under *Unreleased*; a release turns that
heading into `## [0.2.0] - 2027-01-15`. Write for the person who uses Kvarts, not for the one who reads the code.
The same list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md); both change together.

## [Unreleased]

## [0.3.0] - 2027-01-02

### New
- Settings → Updates also updates the system and Flatpak apps: it shows what is out of date and “Update all” installs it,
  after your password. A new kernel or KWin asks for a restart or a new login. Programs from the AUR are only listed
- Extensions (`Settings → Extensions` and `kvarts-ctl ext`): run standalone third-party overlays and utilities alongside
  the shell. Each extension runs in its own isolated unit with memory and CPU limits, per-extension permissions, and a
  `bwrap` sandbox that hides personal files and network unless granted; crashing or frozen extensions are disabled
  automatically. Ships with the “Activate Linux” example extension and new platform APIs (private storage, virtual
  desktops, global application menu, cover-art colour palette, GPU and fan readings, controlled HTTP requests, live window
  geometry, device connection events, and system sounds)
- Full keyboard settings: all XKB layouts and variants with search, switching policy (global, per desktop, per application
  or per window), Caps Lock and Compose key options, Swap Left Alt and Super, NumLock at login, and a keyboard backlight
  slider
- Full mouse and touchpad settings: enable or disable a device, double-click interval, scroll while holding the middle
  button, touchpad scroll method (two fingers or edge), clickpad right-click method, tap-and-drag and drag lock, disable
  while typing, and disable when an external mouse is plugged in
- Live sound settings: Settings → Sound stays in sync with PipeWire in real time and adds microphone mute, card profile
  and port switching (Bluetooth A2DP/headset, HDMI, surround), volume above 100% (up to 150%), left/right speaker test,
  and a button to open the per-application volume mixer
- Laptop power settings: power profile switcher with automatic power-saver on battery, power button and lid close actions
  (separate on AC and battery), dimming the screen before turning it off, a separate lock timer on battery, low and
  critical battery thresholds and actions, and a battery charge limit where hardware supports it
- Hidden window indicator while screen sharing or recording: corner brackets, a solid or dashed border, or a top badge in
  your chosen width and colour mark windows hidden from capture — visible only to you, never in the share or recording
- More settings across existing pages: automatic login on the Login screen page, `autoconnect` toggle for saved Wi-Fi
  networks, computer name editing and a list of all drives on About system, first day of the week and local-time hardware
  clock (for dual-boot with Windows) on Date & time, a font picker for application fonts, on-demand generation of missing
  locales from `/etc/locale.gen`, and shortcuts for locking the screen (`Super+L`) and switching or moving windows to
  desktops 1–4

### Changed
- Clean installs finish out-of-the-box setup automatically: `NetworkManager` and `bluetooth` are enabled, emoji and CJK
  fonts are installed, KWallet unlocks automatically at login via PAM, the Kvarts boot splash (Plymouth) and login screen
  (`greetd`) are configured automatically (`--no-boot` to skip), and basic everyday apps (terminal, browser, editor,
  image/video/PDF viewers) are offered when missing (`--minimal` to skip)
- Developer utilities such as Qt Designer, Assistant, Linguist and QDBusViewer are hidden from the launcher by default
- Installing, removing or editing a package's settings updates an open Settings window live without restarting it

### Fixed
- Taskbar, overview and tooltip icons now show live Wayland window icons with better desktop-entry matching, and system
  tray icons follow the active icon theme, recolour monochrome `-symbolic` icons for light/dark themes and Liquid Glass,
  and fall back cleanly when an icon is missing
- Hidden windows dragged with the jelly effect now bend their veiled shape smoothly in screen shares and recordings too
- Unlocking the screen no longer stalls after a wrong password or fast typing on `kscreenlocker` 6.8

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
