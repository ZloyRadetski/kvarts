<div align="center">
<img src="docs/media/readme/banner.svg" alt="Kvarts: a Wayland desktop on KWin, Quickshell and Rust" width="100%">
<br><br>
<a href="#install"><b>Install</b></a> &nbsp;·&nbsp; <a href="docs/CUSTOMIZING.md">Customize</a> &nbsp;·&nbsp; <a href="docs/facet/README.md">The look</a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md">Contribute</a> &nbsp;·&nbsp; <a href="README.ru.md">Русский</a>
</div>

<br>

**Kvarts** is a desktop for Linux: panel, launcher, widgets, file manager, settings, lock and login screens. KWin moves the windows, Quickshell draws, small Rust daemons do the work. It needs no Plasma.

> [!NOTE]
> Kvarts is young. It is used every day on Arch and CachyOS and is not tested on other systems.

<a href="docs/media/shots/desktop.png"><img src="docs/media/shots/desktop.png" alt="The desktop: a halftone moon, a clock, a week, a to-do list and the panel" width="100%"></a>

<h2><img src="docs/media/readme/principles.svg" alt="I. Principles" width="100%"></h2>

<table>
<tr>
<td width="33%" valign="top">
<h3>Customization</h3>
<p>Panel, launcher, notifications, window frames, even the login screen are packages. Take one out, put yours in.</p>
</td>
<td width="33%" valign="top">
<h3>Security</h3>
<p>Sockets only you can open, passwords only in PAM and polkit. A package says what it wants before you install it.</p>
</td>
<td width="33%" valign="top">
<h3>Speed</h3>
<p>Daemons sleep until something happens. What is not on the screen is not built, and heavy work runs outside the shell.</p>
</td>
</tr>
</table>

<h2><img src="docs/media/readme/tour.svg" alt="II. A look around" width="100%"></h2>

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/files.png"><img src="docs/media/shots/files.png" alt="The file manager with a grid of pictures and a panel of details"></a>
<br><b>Files</b><br>Tiles, list or columns, tags, quick look, archives opened like folders. The same window is the file dialog.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/launcher.png"><img src="docs/media/shots/launcher.png" alt="The launcher over a dimmed desktop"></a>
<br><b>Launcher</b><br>Programs, pictures, files and recent things from one line.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/settings.png"><img src="docs/media/shots/settings.png" alt="The settings window on the Wallpaper page"></a>
<br><b>Settings</b><br>One window for everything, with search. Each monitor and each profile can have its own values.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/widget-editor.png"><img src="docs/media/shots/widget-editor.png" alt="The widget editor beside a smaller desktop"></a>
<br><b>Widgets</b><br>Thirty-eight of them. Put them in front of the picture or behind the person in it.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/shortcuts.png"><img src="docs/media/shots/shortcuts.png" alt="A sheet with all keyboard shortcuts"></a>
<br><b>Shortcuts</b><br><kbd>Super</kbd>+<kbd>.</kbd> shows every shortcut that works right now. Search by action or by key.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/shelf.png"><img src="docs/media/shots/shelf.png" alt="The shelf at the edge of the screen and a notification"></a>
<br><b>Shelf</b><br>A place to put files, links and text aside while you carry them elsewhere.
</td>
</tr>
</table>

<h2><img src="docs/media/readme/parts.svg" alt="III. Swap any part" width="100%"></h2>

Every part sits in a **slot**. A package for a slot is a folder with a <code>kvarts.toml</code> and a <code>Main.qml</code>; its options appear in Settings by themselves.

<table>
<tr>
<td width="26%"><b>On the desktop</b></td>
<td>panels and their parts, widgets, wallpapers, launcher, shelf, overview, notifications, volume and brightness display</td>
</tr>
<tr>
<td width="26%"><b>Windows</b></td>
<td>window frames, <kbd>Alt</kbd>+<kbd>Tab</kbd> switcher, snap outline, animations</td>
</tr>
<tr>
<td width="26%"><b>Tools</b></td>
<td>file manager and file dialog, colour picker, clipboard history, screen recorder, weather</td>
</tr>
<tr>
<td width="26%"><b>Coming and going</b></td>
<td>boot splash, login screen, lock screen, password prompt, session menu</td>
</tr>
</table>

<a href="docs/media/shots/charcoal.png"><img src="docs/media/shots/charcoal.png" alt="The same desktop in the Charcoal theme" width="100%"></a>
<p align="center"><sub>The same desktop in the Charcoal theme: other colours, fonts and corners, one click.</sub></p>

<h2><img src="docs/media/readme/build.svg" alt="IV. How it is built" width="100%"></h2>

<img src="docs/media/readme/layers.svg" alt="IV. How it is built" width="100%">

Each slot runs in a process of its own, so a broken widget does not take the panel with it. A package lists the permissions it wants, and the daemons refuse some of what it did not list. That is openness, not a sandbox: [what is protected and what is not](SECURITY.md).

<a id="install"></a>

<h2><img src="docs/media/readme/install.svg" alt="V. Install" width="100%"></h2>

One command, on Arch, CachyOS and their relatives:

```bash
curl -fsSL https://raw.githubusercontent.com/ZloyRadetski/kvarts/main/install.sh | bash
```

It shows the missing packages and asks before installing them, all from the official repositories. Then it downloads the
last version, checks its signature and puts it into your home folder. Log out and choose **Kvarts** on the login screen. Your other desktops stay as they are.
**To update, open Settings → Updates** or run `kvarts-update apply`; [how updates work](docs/UPDATES.md).

<details>
<summary><b>By hand, and the details</b></summary>
<br>

**Read it first, then run it:**

```bash
git clone https://github.com/ZloyRadetski/kvarts.git
cd kvarts
./install.sh
```

- `./install.sh --check` only names the missing packages, `--yes` installs them without a question
- the packages, and what the optional ones add: [packaging/arch/packages.sh](packaging/arch/packages.sh)
- `./install.sh` builds the sources you cloned; the command above does so with `| bash -s -- --source`, or while no version is released
- once a day Kvarts asks GitHub for a new version and sends nothing about you; `updates.check = false` stops it
- the sources stay in `~/.local/src/kvarts`; `KVARTS_SRC=…` chooses another folder
- network settings work through NetworkManager and Bluetooth through BlueZ: the script installs both but does not switch them on
- `KVARTS_NO_ROOT=1 ./session/install.sh` updates only your own files, without a password
- `./session/build.sh --tree DIR` puts a finished build into a new folder; `DIR/session/install.sh` installs it without compiling the programs again
- what changed between versions: [CHANGELOG.md](CHANGELOG.md)

</details>

<h2><img src="docs/media/readme/develop.svg" alt="VI. Develop" width="100%"></h2>

```bash
cargo test --workspace        # tests
scripts/kvarts-dev            # the shell in a session of its own
kvarts-lockscreen preview     # the lock screen, in testing mode
kvarts-greeter preview        # the login screen, in a window
```

Start with [CONTRIBUTING.md](CONTRIBUTING.md).

<h2><img src="docs/media/readme/docs.svg" alt="VII. Documents and licence" width="100%"></h2>

<table>
<tr>
<td width="36%"><a href="docs/CUSTOMIZING.md"><b>Customizing</b></a></td>
<td>themes, profiles, your own packages</td>
</tr>
<tr>
<td width="36%"><a href="packages/README.md"><b>Packages</b></a></td>
<td>what a package is made of</td>
</tr>
<tr>
<td width="36%"><a href="docs/facet/README.md"><b>The look: Facet</b></a></td>
<td>colours, corners, type, behaviour</td>
</tr>
<tr>
<td width="36%"><a href="docs/LOCALIZATION.md"><b>Localization</b></a></td>
<td>how to translate Kvarts</td>
</tr>
<tr>
<td width="36%"><a href="docs/WIDGET-API.md"><b>Widget API</b></a></td>
<td>in Russian</td>
</tr>
<tr>
<td width="36%"><a href="docs/ARCHITECTURE.md"><b>Architecture</b></a></td>
<td>in Russian</td>
</tr>
<tr>
<td width="36%"><a href="docs/PLAN.md"><b>Plan</b></a></td>
<td>in Russian</td>
</tr>
</table>

Kvarts is free software under [GPL-3.0-or-later](LICENSE): use it, change it, share it, and keep your changed version open too when you share it. Fonts, protocols and pictures of others are listed in [THIRD-PARTY.md](THIRD-PARTY.md). Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md). Found a hole? See [SECURITY.md](SECURITY.md).

<img src="docs/media/readme/foot.svg" alt="" width="100%">
