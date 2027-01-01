# Glass: the trial (stage 5, items 5.1 and 5.2)

Tried: `github.com/4v3ngR/kwin-effects-glass`, commit a589608 (version 1.6.3), against KWin 6.8.4 and Quickshell 0.3.2.
Where: the hidden nested session (`kvarts-dev virtual`), real GPU (NVIDIA RTX 4060, OpenGL ES), one screen 1600×900,
scale 1, SDR. Test scene: striped window, a "secret" window, translucent plates in layer windows named `kvarts-dock`.

**Short answer: real glass works.** The effect's shader is usable. Its way of finding the shape of a surface is not.

## Facts

### Build and load
- It builds and loads. CMake is not installed here, so it was built by a script (moc, kconfig_compiler, rcc, g++);
  no changes to the sources, no warnings shown. The settings window was not built.
- Code: `src/blur.cpp` (a fork of KWin's blur), `src/shaders/`. Glass is in `glass.glsl`, `snells-glass.glsl`,
  `rim.glsl`, `oklab.glsl`; the last pass is `onscreen_rounded.glsl`; blur is `downsample.glsl` and `upsample.glsl`.
- Passes per surface: copy what is under it; N downsamples and N−1 upsamples (dual Kawase, N = 1…4 by strength);
  one final pass to the screen with the last upsample, refraction, tint and rim; an optional noise pass.

### Region from the shell
- KWin offers `ext_background_effect_manager_v1` and reports the blur capability once the effect is loaded.
- `BackgroundEffect.blurRegion: Region { item: plate; radius: 24 }` sends `set_blur_region`, and glass appears there.
  Unloading and loading the effect again while the shell runs brings the glass back.
- The effect reads `surface->blurRegion()` and hears `SurfaceInterface::blurChanged`.
- KWin sees a layer named `kvarts-dock` as a normal window, not a dock (`dock=false normal=true`). That made "show
  desktop" hide the taskbar, so the taskbar's layer is named `dock` now. The real taskbar did not set a blur region at the
  time, so it got no glass.
- The real taskbar surface is 1600×76, much larger than the visible bar.

### Shape and corners
- Region corners are a staircase of rectangles with hard edges: visible at radius 10 and 24, at 4× zoom.
- A 45° cut made of one rectangle per pixel row looks clean (1 px steps, no smoothing).
- The effect's own rounding is smooth, but it rounds the **window frame**, with one radius per window type from its
  settings. It cannot take a radius from the surface, and it cannot cut corners.
- The shader assumes the region is as large as the window (seen in the code): the refraction shape is computed with the
  frame size but stretched over the region's bounding box. So a plate inside a larger surface gets a distorted edge,
  and two plates in one surface are treated as one shape.
- The refraction corner radius is forced to 64…128 px (`glass()` in `glass.glsl`), whatever the plate's radius is.

### Movement and fading
- While a surface moves, the glass moves with it in the same frame (captured during an animation: no offset).
- Content that fades inside the window: the glass stays at full strength.
- KWin window opacity 0.3: the content fades, the glass does **not** (the effect still got opacity 1.00).
- From the code: a window that is scaled or moved by a KWin animation is skipped (`shouldBlur`), so it has no glass
  during such an animation; fades made by KWin effects are applied to the glass squared. Captures of a plate being
  shown were not clear enough to confirm either.

### Privacy: windows hidden from screen sharing
- Screenshot (`CaptureWorkspace`): a window with `excludeFromCapture` is **not** seen through the glass.
- A real screen cast (PipeWire stream, private server, KWin's own screencast protocol), with the window hidden while the
  stream was running: frames 0–14 show it, frames 15–38 have not one pixel of it, under the glass or elsewhere.
- With `kwin/veil` loaded, the glass shows what the veil draws (black shape, or blurred shape), not the window.
- Why (from the code): textures are kept per render view, and a capture is a view of its own without the hidden window.

### Cost
- Nothing changes: 0 glass repaints in 3 s and in 5 s.
- A small surface changes away from every plate: 0 repaints.
- A surface under the plates repaints (a 60 px square moving in a full-screen window): every plate over it was redrawn,
  with the whole area copied and all passes run. The blurred result is not kept, only the copy of the background.
- Full screen window: no special case. `blocksDirectScanout()` returns false; only a running full-screen *effect*
  (overview) turns glass off. Plates on the overlay layer above a full-screen window keep their glass.
- The effect is off while the screen is locked (`isActive`).

### Colour and HDR (read only, not tested)
- Offscreen textures take the format of the render target (not only 8 bit).
- There is no colour management at all: no `colorDescription`. Tint, glow and rim colours are plain sRGB numbers mixed
  into whatever space the output uses, and the Oklab saturation code assumes sRGB.

### Other faults seen in the code
- The destructor has `#ifdef GLASS_WIN_67` (typo), so the blur capability is never taken back on unload.
  Our fallback (5.9) must not trust the capability alone.
- It changes the window's corner radius (`setBorderRadius`), which other parts of KWin see.

## Guesses (not proven)
- All plates were redrawn by a small movement probably because Qt damages its whole surface on every frame.
- On HDR the tint and rim will likely look wrong in brightness and hue. Item 5.3 has to show it.
- The missing window opacity is probably because KWin 6.8 applies it to the scene item, not to `WindowPaintData`.

## Recommendation: write our own `kwin/glass`, take the shader, not the effect

**Take** (keep authors and GPL notices; `blur.cpp`, `blur.h`, `main.cpp` say GPL-2.0-or-later, the `.glsl` files have no
header, so credit the repository, commit and `metadata.json` authors in each file and in THIRD-PARTY.md):
- `downsample.glsl`, `upsample.glsl`;
- `snells-glass.glsl` (refraction), the parts of `glass.glsl` and `rim.glsl` that we really use;
- the frame of `blur()`: textures per view, copying only the damaged part, the pass loop.

**Drop:** forced blur by window class, decoration blur, X11 and old KWin branches, the settings window, KConfig, all
guessing of corner radius by window type, dynamic corners, `setBorderRadius`, noise (add only if banding shows).

**Shape per surface.** The protocol carries only rectangles. So:
- the region says *where* plates are: each separate piece of the region is one plate, its bounding box is the plate;
- the runtime file `$XDG_RUNTIME_DIR/kvarts/glass.json` (like `veil.json`) says *how*: for each layer-shell scope
  (`dock`, …) the material, radius, corner kind (round or cut), strength, edge width, tint, dim, saturation.
  The scope is read from `LayerSurfaceV1Interface::scope()`, as `kwin/snow` does.
- The shader draws the mask itself from a signed distance to a rounded or cut rectangle, smoothed. The shell then sends
  a plain rectangle per plate, or a region slightly inside the shape. Refraction uses the same distance and radius.
- Menus and popups with other scopes need their own scope names. Touching plates must not merge in one surface.

**KWin 6.8.4 API** (all used by the trial effect and compiled): a plain `Effect` with `drawWindow` (returns bool) that
draws glass and then the window; `prePaintWindow(RenderView *, …)` with `setTranslucent()`; `BackgroundEffectItem` to
widen repaints by the blur reach; `SurfaceInterface::blurRegion`/`blurChanged`; `backgroundEffectManager()`
`addBlurCapability`/`removeBlurCapability`; `GLFramebuffer::blitFromRenderTarget`, `ShaderManager`.
`OffscreenEffect` is the wrong tool: it redraws a window's own picture and does not see what is behind it.

**Also do:** multiply glass by the window's real opacity; keep glass during move and scale animations (transform the
shape); convert tint and rim into the output's colour space; keep the blurred result while nothing under it changed;
skip surfaces fully covered; remove the capability on unload. Do not rely on stock blur and glass together.

## Not checked
- HDR, a second screen, scale 1.25, rotation, NVIDIA on a real output, Intel/AMD.
- Frame times and GPU load (only the number of repaints was counted).
- A cast of one window or of a region, and a portal cast (the test used a whole-output stream).
- A real Kvarts menu or popup surface.

# The effect `kwin/glass`

Written after the trial, along the recommendation above. `kwin/glass` is the effect, `crates/kvarts-wmd/src/glass.rs`
loads it while `$XDG_RUNTIME_DIR/kvarts/glass.json` asks for glass. The format of the file is in the head of
`kvarts-glass.cpp`. The settings daemon writes the file; it leaves out `tint` and `opacity`, so nothing is tinted: the
shell paints its own colour over the glass.

## How it works

### Who gets glass
Only surfaces of Quickshell that ask for a blur region.
- **Layer windows** whose scope is in `surfaces` or starts with `kvarts-`; the others of the shell (`on-screen-display`,
  `tooltip`, `utility`, …) must be listed to get it. Without an entry: `panel`. A `PanelWindow` that names no layer
  (`WlrLayershell.namespace`) gets none; a test asks every one of ours for a name.
- **Popups** (menus, tips, cards) whose chain of parents ends in a window of Quickshell of the same client. Material:
  `popups`, else `menu`, else `panel`.
- **Ordinary windows** with the app id of Quickshell (the clipboard history). Material: `windows`, else as for popups.
- Foreign programs never, whatever they ask for.

### Shape
- One plate per separate piece of the region, or the `plates` of the file.
- The corners are measured from the piece: the region sends a rounded rectangle as a staircase, and the area it lacks of
  its bounding box is (4 − π) r². Capped at half the shorter side; under 4 pixels missing means square. Each plate has its
  own. `"cut": true` at the top makes them 45° cuts of the same size. A `radius` or `cut` in a surface's entry wins.
- Mask, refraction and rim come from the signed distance to a rounded or cut rectangle.
- The lens and the bending of the body follow kwin-effects-glass, the light on the edge follows liquid-glass-studio (see
  `THIRD-PARTY.md`). They stand between `// ---- liquid glass` and `// ---- end of liquid glass`, the same text in the
  effect and in `shell/qml/Kvarts/Controls/glass.frag`; a test keeps them equal.
- `dim` of clear glass (`kind = "glass"`) works by the light around the point: dark pictures stay as they are, white
  comes down to `dim`. Frosted glass is dimmed evenly.
- `theme.transparency` (0 to 100, 50 is the rice as made) changes tint, `dim` and `blur` of all glass in `style.rs`.

### Beyond the plate
Three keys of a material, each 0..1 and 0 unless a rice asks for it:
- `shadow`: a wide soft shadow that lies lower and a narrow one at the edge. It is deeper over what is bright, and the
  colours behind bleed into it. It is never drawn under a plate of the same surface, nor onto the next monitor.
- `spill`: light from up to 30 px beside the plate falls on its edge. It is added before the dimming, so the contrast of
  text is as promised.
- `depth`: a large plate is thicker than a small one: wider lens, more blur, longer shadow (0.8 to 1.2 of the value).

For the first two the picture behind is taken wider than the plate. All plates of a surface take their pictures first,
then come all shadows, then all plates. KWin tells a window only its own part of what is painted; the shadow lies outside
it, so the effect goes by the painted part of the whole screen. With all three at 0 nothing wider is taken.

### Light or dark
`flip` of the panel's material (0..1, 0 = never): over something brighter than that the glass turns light, over something
darker it is dark again. The way back begins 0.12 lower, so that a picture near the limit does not make it flicker.
Only the taskbar turns, menus keep the look of the theme.
- Light glass is the same formula in the negative (`toned` in `liquid.h`): what is dark behind is lifted as far as what is
  bright was dimmed, so the contrast of text is promised in the same way.
- Measuring: after a new picture behind the plates, at most once in 120 ms, the blurred picture of every plate is copied
  into 64×4 pixels and read without waiting for the GPU. When nothing moves behind, nothing is measured. With OpenGL ES a
  driver may give bytes where floats were asked for; the effect asks for the real type and reads that.
- The colours on the glass belong to the shell. The effect writes `glass-light` into the runtime folder,
  `{"<layer>@<screen>": 1}` for what is light. QML reads it as `Glass.lights`; `GlassTone` turns the colours of a window
  in the time the glass takes, and a part of a panel uses `Glass.ink(bar, colour)`.
- A panel that does not turn its colours would be unreadable on light glass. So `kvarts-configd` passes `flip` on only
  when the panels of all monitors say `turns_light = true` in their manifest, the theme is dark and "less transparency"
  is off.
- A recording never turns the glass, only the screen does.

### Fading
Glass does not only become less clear: the bending, the light on the edge and the shadow grow, and opacity just hides the
first, flat part of it. The shell fades and moves its cards inside the window, which the effect cannot see. So the glass goes by the region:
from none to some it comes in over `fade` ms (`kvarts-configd` writes 260 times the speed of animations; at most 1000, 0 = at once); when the region
becomes empty the last plates go the same way in 0.6 of the time. A region that changes size or place does not fade, and one that returns half way turns
back from where it was. Repaints of the plates are asked for only while fading. A surface that closes takes its glass
with it (it follows KWin's closing animation, if there is one).

### The rest
- Glass fades with the window's opacity and follows KWin's animations.
- Each view (the screen, each recording) has its own pictures of what is behind a plate. The blur passes are skipped
  when no window at or under the plate changed below its own window. A repaint that neither a window nor a fade explains
  (an effect painting by itself) blurs again.
- Full screen window: surfaces stacked under it are neither drawn nor computed; surfaces above it (a notification, the
  on-screen display, the launcher over a game) have their glass. A full screen window that asks for glass itself does
  not count.
- KWin's own blur may stay loaded: it is told that our windows are transformed, which makes it leave them alone (checked:
  the same picture to the pixel with and without it).
- `glass-active` exists while the effect is loaded and its shaders compiled; the blur capability is taken back on
  unload. `kvarts-wmd` removes a mark left by a KWin that crashed.

## Checked in the hidden session
KWin 6.8.4, RTX 4060, OpenGL ES, 1600×900 logical, scale 1 (the placing of plates also at 1.25 and 1.5, before popups
and measured corners).
- Rounded and cut corners without stairs; two plates of one surface, each with its own edge; frosted and glass.
- A KWin window moved under a plate, the plate moving, window opacity 0.3, `"off"`, a broken file, unload and load
  while the shell runs, surfaces closed and opened again, the client gone.
- Nothing changes: 0 repaints in 4 s. A change away from every plate: 0 repaints.
- The plate's own content changes: redrawn, not blurred again. A GTK window changing a small box clear of a plate it
  lies under: the plate is not blurred again.
- Full screen window: no repaints of glass under it, also while things move in it. A notification over it: glass, 0
  repaints while nothing moves, one per movement under it.
- Menus (measured radius 17.3 for 18, 10.8 for 10, 30.2 for 30, 3.1 for 4), popups of popups, popups of an ordinary
  window, an ordinary window of the shell; cut corners; material fallbacks. A window and a popup of a Quickshell with
  another app id, both with a blur region: no glass.
- Fade in and out in pictures and in levels, turned back half way, the window closed while fading, unload while fading.
  0 repaints after a fade. A card growing inside its window: the fade runs once.
- Privacy: screenshot with the hidden window: not in the glass (also under a popup, and above a full screen window),
  neither with `kwin/veil` drawing black. A screen cast
  over PipeWire with the window hidden while it ran: the 15 frames before have it under the plate (57453 pixels of its
  colour), the 34 frames after have none.

## Cost
`KVARTS_GLASS_TIME=1` in KWin's environment sums the time of the glass with the GPU waited for (the wait itself is
counted too, so these are upper bounds); `debug kvartsglass ""` on `/Effects` shows it with the counters.
- Without the effect: nothing. With it and nothing moving: nothing.
- Blurred again: 0.13 ms per plate (7 plates, about 0.5 million pixels together: 0.9 ms per frame).
- Reused: 0.08 ms per plate.
- A card growing inside its window has a new size every frame: new textures and a new blur each time, 0.6 to 0.8 ms per
  frame for 300×200. Once it measured 6 ms; the machine was busy with other work, the cause is not known.

Qt damages its whole surface on every frame, so anything moving in a Qt window under a plate (also in the full screen
layer of the desktop widgets) blurs that plate again each frame.

## Colour and HDR
Tint and rim are converted from sRGB into the colours of the output with KWin's `ColorDescription`; dimming is converted
so that ordinary white keeps its ratio; saturation is mixed by Rec. 709 luma in the output's own encoding. **HDR was not
tested**, and neither was a real monitor, a second screen, rotation, the frame rate while dragging, the snow above
glass, or a portal cast of a single window. Direct scanout cannot be seen in the hidden session: the effect never asks
to block it. The screen cast was not repeated after popups, fading and the full screen change.

## A window that paints its own picture

KWin only bends what lies *behind* a window. The widgets lie in the window of the wallpaper itself, so there `GlassPlate`
draws the glass with `GlassOver.qml` and `glass.frag`: the same maths and the same values of the material. Such a window
says `glass: false` and hands its picture over as `glassPicture`, a small `ShaderEffectSource`. Packages do nothing for it.
The lock screen cannot reach `Kvarts.Controls` and has a copy of the shader; a test keeps the two equal.

## A window while it is dragged or resized

Settings, Animations, "Glass windows": "Glass while dragging" (`anim.drag_glass`) and "Glass while resizing"
(`anim.resize_glass`), each on its own and off by default. The background of the window becomes
glass in the hand and comes back when it is let go. It is part of the effect of the wobbly windows (`kvartsjelly`), since
only one effect may have the picture of a window; `kwin/motion/drag-glass.h` draws it with the same `kwin/glass/liquid.h`
as `kvartsglass`, which need not be loaded.

- **Not the windows of the shell** (the clipboard history, the pickers). Each is a card with clear corners, which this glass
  would fill, turning the card into a rectangle. One with a plate of `kvartsglass` under it does not wobble either: the plate
  is drawn flat and would stay where the window was.
- **What is background.** A program does not say. When the window is taken it is drawn once at 192 pixels and read back;
  up to four colours that each fill 5 % of it are its background (`backs.h`). The shader takes these colours out and keeps
  what stands on them, with soft edges. So a light button of the same colour as the page turns to glass too, and a window
  that is all photo or film has no such colour and stays as it is.
- **What it is made of** comes from the look, as the plates of the shell do: configd writes `dragged` into `glass.json`,
  the values of the look's menus, or of Liquid Glass's where those are not glass. Both effects read a material with
  `kwin/glass/material.h`. "Transparency of glass" counts here too. The corners stay those of the window, and it casts its
  own shadow. "Colour of the window" (`anim.drag_glass_colour`, 5) is the user's: how much of its own background stays.
- **Text stays readable.** Under a dark background the glass is dark, under a light one light (`toned`), and glass whose
  brightness is still far from the window's own is drawn towards the window's colour.
- "Less transparency" turns it off. "Less motion" only takes the wobble; without animations the glass comes at once.
- Checked in the hidden session: dark and light windows, Qt, GTK and Slint, a busy bright wallpaper, a window below,
  with and without wobble, animations off. Not checked: HDR, two screens, scales other than 1, the time it takes.
