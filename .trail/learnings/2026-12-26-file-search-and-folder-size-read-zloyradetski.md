---
title: "File search and folder size read the disk with eight threads, and the search no longer gives up early"
author: ZloyRadetski
date: 2026-12-26
branch: architecture
cost: { minutes: 367, tokens: 4525976 }
id: l-6a1bad14
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-filed/src/fs.rs
  - crates/kvarts-filed/src/main.rs
  - crates/kvarts-filed/src/ops.rs
  - crates/kvarts-filed/src/walk.rs
  - crates/kvarts-proto/src/lib.rs
  - shell/kvarts/modules/FileBrowserModel.qml
  - kwin/curtain/kvarts-curtain.cpp
  - shell/greeter/Screens.qml
  - shell/kvarts/modules/Wallpaper.qml
  - crates/kvarts-config/src/palette.rs
---

## Decided
Both go through one shared parallel folder walker; use it for anything else that reads a whole tree. The old search stopped silently after 25,000 items and 8 levels, so in a home folder of 930,000 items it missed most matches (64 of about 6,600 for "png"). Now it covers everything, until 5,000 matches. Long searches send what they have found so far, ever more seldom, because each list is drawn anew.
Measured with a warm cache: folder size of the home folder 0.80 s -> 0.16 s, /usr 0.38 s -> 0.07 s; a whole search of the home folder's visible files about 10 ms.
In the code: crates/kvarts-filed/src/walk.rs, `search` in fs.rs, `count_folder` in ops.rs, `partial` in DirListing, `_growing` in FileBrowserModel.qml. Measure with the ignored tests `count_live` (KVARTS_COUNT) and `search_live` (KVARTS_FIND).
Nothing was changed: the user sees a blink at the first login after power-on, while the desktop loads, and the cause is not proven. The next evidence has to come from a real login (a slow-motion video, or a read-only record of the video outputs), because nested sessions look smooth.
Main suspicion, unproven: the NVIDIA driver sets the outputs up again when the login screen's KWin hands the card to the user's KWin (about 0.9 s without a new frame). Second: the panel and widgets coming in a little later.
The theme can take its colours from the wallpaper: only the accent, or all surfaces and text too. The layers are theme, then wallpaper, then what the user set by hand, so nobody loses their own colours. Brightness stays that of the theme, because contrast was tuned there and any picture must leave text readable; colours that mean something (danger, attention) are never touched. It is off by default: the look belongs to the theme until the user asks. One extractor serves the theme, the cut-out tool and widgets.
With several monitors the first one with a readable picture counts, unless the user picks one.
A slideshow is followed: only the wallpaper window knows the picture it is at, so it writes the path to a small file in the runtime folder, and the settings service watches that.
A rice is a folder that holds other packages (a taskbar, for example), and the look of a detail such as the slider is written once and applies everywhere, because the user wants making rices to be as easy as possible.
The plan puts a rice's packages above a theme's settings, because the default theme names packages itself and would otherwise cancel those of any rice. The user's own choices stay on top.
In the code: the plan is docs/RICES.md; the default theme's choices are [settings.slot] in themes/default.toml.
- Our glass is its own KWin effect and runs before KWin's blur. Its windows are handed on as transformed, which is the one
  thing stock blur and contrast skip on; otherwise the same region is blurred twice.
- The blurred picture is kept per plate and per view (screen and recording never share one, so hidden windows cannot
  leak) and made again only when a window at or under the plate changed, or when no window anywhere explains the repaint.
The look of every rice comes from shared materials and parts, so a rice changes one value and every place follows. Glass behind windows is drawn by our own window manager effect, because only it sees what lies behind a window. Widgets lie in the window of the wallpaper itself, so the shell draws their glass with the same maths over a small copy of that picture; the lock screen does the same over its own picture and never sees the desktop.

In the code: `kwin/glass/kvarts-glass.cpp`, `Kvarts.Controls` `Surface` → `GlassPlate` → `GlassOver` + `glass.frag`, the window property `glassPicture`. `packages/greeter/kvarts` has a copy of the shader and a test compares them.

## Tried and ruled out
- Fewer threads on a hard disk: no gain was seen; 8 and 16 threads were slightly better per file than 1, though the numbers are noisy.
- Asking for files in the order of their inode numbers on the hard disk (ntfs3): no gain.
- Different pictures: on the main monitor the login screen's last picture, drawn by Qt, equals the desktop's ready copy pixel for pixel; on the second one they differ only at the level of scaling.
- Different colours of the ready copy and the real wallpaper window: a full ramp of grey, red, green and blue gave no difference in an isolated KWin. That was without HDR.
- Different monitor settings: mode, HDR, brightness and colour settings of both sessions are the same.
- The process that keeps the card open ending too early: it lived its full 8 seconds, and the kernel console never took the screen over in that boot.
Telling the picture only when the shown path changes: a slideshow that begins at the chosen picture does not change it, so an old file could stay valid. The index is watched too.
Ready glass libraries for the shell itself: on Wayland a panel cannot see what is below it, so a shader in QML refracts only its own window. MacShell and HuskarUI (both MIT) are useful only as examples of edges and highlights; qt-liquid-glass is macOS only and has no licence.
The best base found by reading is kwin-effects-glass (GPL-3.0, blur and refraction), with Better Blur DX as the spare.
- Window::damaged alone to know what changed: it says no region. The surface's damage signal is used, and only programs
  with partial damage (GTK) gain from it; Qt damages its whole surface every frame.
Glass inside glass: two blurs on top of each other look dirty and cost twice, so an inner surface is painted dense. Making the widgets glass through the window manager: it bends only what is behind the window, and the wallpaper is in the same window. An image as a plain property of the shader for the lock screen: it knows nothing of the crop, so a hidden small item is used as the source.

## Watch out
- The first count of a folder on the hard disk stays slow, about 0.5 to 1 ms per file; only repeats come from the kernel's cache. Each folder can be measured cold only once without root.
- A refresh must not replace a whole list with the beginning of a new search, so partial lists are ignored then.
- With more than 5,000 matches, which ones are shown can differ a little between runs.
- HDR and the driver's own mode change cannot be seen in a nested or virtual KWin.
- Comparing the wallpaper files with a plain resize shows a false difference: the shell crops to the screen's shape.
- A program that opens the graphics card while nobody controls it becomes its controller and could block KWin: start a watcher only after KWin runs, and give the right up at once.

In the code: kwin/curtain/kvarts-curtain.cpp, hold_picture in scripts/kvarts-greeter, shell/greeter/Screens.qml, shell/kvarts/modules/Wallpaper.qml. Times: journalctl -b | grep -E "kvarts-curtain|desktop shown|session closed for user greeter". NVIDIA answers "not supported" to DRM_IOCTL_CRTC_GET_SEQUENCE; GETCRTC works without root.
AVIF and JPEG XL cannot be decoded by the image library: such a wallpaper leaves the theme's own colours.
In a hidden test session the fake monitor folder must be named as the window manager names its output (Virtual-0), or the slideshow's file is written for a monitor the settings service does not know, and the colours seem not to follow.
Raw frames from the window manager's screenshot call may have red and blue swapped against what the script assumes; check colours by the service's values.
In the code: `crates/kvarts-config/src/palette.rs`, `Store::look`, `settings/16-colors.toml`, `shell/kvarts/modules/Wallpaper.qml`, `KVARTS_DRM_DIR`.
KWin 6.8.4 and Quickshell 0.3.2 both contain ext-background-effect, so a window should be able to say where it wants glass. This was seen in the binaries, not tried live.
Facet forbids blur and shadows, so glass belongs to its own rice and the default look must not change.
Windows hidden from screen sharing must not show through the glass in a recording.
- A surface can outlive its window and get a new one: connections to it must be dropped when the window is deleted.
- Plates above a full screen window get no glass, so the shell must draw them densely there.

In the code: `kwin/glass/kvarts-glass.cpp` (`unchanged`, `drawWindow`, `covered`), loaded by
`crates/kvarts-wmd/src/glass.rs`; counters with `debug kvartsglass ""` on `/Effects`.
- Alt+Tab and the snap card are drawn inside KWin without Quickshell. Every new control that `Surface` uses needs a stand-in in `kwin/kit`, or those two stay empty.
- A rice that changes the rest value of a paint must not drop its other states: the main button lost its own colours that way.
- The icon library of KDE is not safe from two threads; asking it from the search thread crashed the launcher. Use `Icons.apart`.
- Hidden test sessions keep about 150 MB each in the runtime folder, which is memory. At most three at once, and delete them.
- Slots without a graphics card draw no shader effects: glass must have a dense fallback everywhere.
