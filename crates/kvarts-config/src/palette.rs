//! The colours of a picture and how bright it is from place to place: a small picture is counted in 16×16×16 buckets.
//! Two users: widgets on the wallpaper (`kvarts-cutout palette`) and the theme that takes its colours from the wallpaper
//! (`theme.wallpaper`, applied in `Themes::resolve_with`). The theme needs one colour of the picture; it is worked out once
//! per file and kept in `~/.cache/kvarts/palette`, since every program that draws asks for it at its start.

use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Mutex,
};

fn hex(c: [f32; 3]) -> String {
    let b = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

fn luma(c: [f32; 3]) -> f32 {
    (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0
}

/// 0..1: how far from grey
fn saturation(c: [f32; 3]) -> f32 {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if hi <= 0.0 { 0.0 } else { (hi - lo) / hi }
}

/// `dominant` (the biggest group), `accent` (the group that is both big and vivid; the dominant one when the
/// picture is grey), `light` and `dark` (the average of the lightest and of the darkest tenth)
pub fn of_pixels(pixels: &[[u8; 3]]) -> Option<Value> {
    if pixels.is_empty() {
        return None;
    }
    // bucket -> (count, sum r, sum g, sum b)
    let mut buckets = vec![(0u32, 0f32, 0f32, 0f32); 4096];
    for p in pixels {
        let i = ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
        let b = &mut buckets[i];
        b.0 += 1;
        b.1 += p[0] as f32;
        b.2 += p[1] as f32;
        b.3 += p[2] as f32;
    }
    let mean = |b: &(u32, f32, f32, f32)| [b.1 / b.0 as f32, b.2 / b.0 as f32, b.3 / b.0 as f32];
    let used: Vec<[f32; 3]> = buckets.iter().filter(|b| b.0 > 0).map(mean).collect();
    let counts: Vec<u32> = buckets.iter().filter(|b| b.0 > 0).map(|b| b.0).collect();
    let dominant = (0..used.len()).max_by_key(|&i| counts[i]).map(|i| used[i])?;
    // vivid and neither black nor white
    let score = |i: usize| {
        let (c, s, l) = (counts[i] as f32, saturation(used[i]), luma(used[i]));
        if s < 0.25 || !(0.12..=0.92).contains(&l) { 0.0 } else { c * s * s }
    };
    let accent = (0..used.len()).max_by(|&a, &b| score(a).total_cmp(&score(b))).filter(|&i| score(i) > 0.0).map(|i| used[i]).unwrap_or(dominant);
    let mut sorted: Vec<[f32; 3]> = pixels.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    sorted.sort_by(|a, b| luma(*a).total_cmp(&luma(*b)));
    let tenth = (sorted.len() / 10).max(1);
    let avg = |s: &[[f32; 3]]| {
        let n = s.len() as f32;
        [s.iter().map(|c| c[0]).sum::<f32>() / n, s.iter().map(|c| c[1]).sum::<f32>() / n, s.iter().map(|c| c[2]).sum::<f32>() / n]
    };
    Some(json!({
        "dominant": hex(dominant), "accent": hex(accent),
        "light": hex(avg(&sorted[sorted.len() - tenth..])), "dark": hex(avg(&sorted[..tenth])),
    }))
}

/// the side of the grid of `tones`
const GRID: u32 = 32;

/// how bright each part of the picture is (0..255), by rows of `GRID` cells each way
fn tones(image: &image::DynamicImage) -> Vec<u8> {
    let small = image.thumbnail_exact(GRID, GRID).to_rgb8();
    small.pixels().map(|p| (luma([p[0] as f32, p[1] as f32, p[2] as f32]) * 255.0).round() as u8).collect()
}

/// by what is in the file, not by its name
fn read(picture: &Path) -> Result<image::DynamicImage> {
    let open = || -> Result<_> { Ok(image::ImageReader::open(picture)?.with_guessed_format()?.decode()?) };
    open().with_context(|| format!("read {}", picture.display()))
}

fn colours(image: &image::DynamicImage) -> Result<Value> {
    let small = image.thumbnail(64, 64).to_rgb8();
    let pixels: Vec<[u8; 3]> = small.pixels().map(|p| p.0).collect();
    of_pixels(&pixels).context("empty picture")
}

pub fn palette(picture: &Path) -> Result<Value> {
    let image = read(picture)?;
    let mut answer = colours(&image)?;
    answer["size"] = json!([image.width(), image.height()]);
    answer["tones"] = json!(tones(&image));
    Ok(answer)
}

// ---- the theme's colours from the wallpaper

/// The vivid colour of a picture, `#rrggbb`. None: it cannot be read. The answer is kept in memory and on disk until the
/// file changes; only the first time costs the decoding, so call it once outside of locks when a picture may be new.
pub fn accent_of(picture: &Path) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
    let meta = std::fs::metadata(picture).ok().filter(|m| m.is_file())?;
    let key = format!("{}\n{}.{}.{}", picture.display(), meta.mtime(), meta.mtime_nsec(), meta.len());
    if let Some(known) = KNOWN.lock().unwrap().get_or_insert_default().get(&key) {
        return known.clone();
    }
    let kept = cache_dir().join(name_of(&key));
    let accent = std::fs::read_to_string(&kept).ok().filter(|c| c.len() == 7 && crate::theme::is_hex(c)).or_else(|| {
        let found = read(picture).and_then(|i| colours(&i)).map_err(|e| eprintln!("kvarts-config: colours of the wallpaper: {e:#}")).ok()?;
        let accent = found["accent"].as_str()?.to_string();
        if let Err(e) = crate::store::write_atomic(&kept, &accent) {
            eprintln!("kvarts-config: {}: {e:#}", kept.display());
        }
        Some(accent)
    });
    KNOWN.lock().unwrap().get_or_insert_default().insert(key, accent.clone());
    accent
}

fn cache_dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join("kvarts-palette-test");
    }
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("kvarts/palette")
}

/// FNV-1a: the same in every program and version, unlike the hasher of std
fn name_of(key: &str) -> String {
    let h = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// Where the shell says which picture of a slideshow a monitor shows: one file per connector, the path in it.
pub fn shown_dir() -> PathBuf {
    let runtime = std::env::var_os("KVARTS_RUNTIME_DIR").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("kvarts")));
    // without a session there is no shell that could write it
    runtime.unwrap_or_else(|| "/nonexistent".into()).join("wallpaper")
}

/// The colour the desktop's wallpaper gives: of the monitor in `theme.wallpaper_monitor`, else of the first one whose picture
/// can be read. `get` = a setting; beside plain keys it is asked for `@monitors` (`[[connector, id], …]`), `@<id>/<key>`
/// (a monitor's own value) and `@<id>/wallpaper.shown` (the slideshow's picture), see `Store::look`.
pub fn wallpaper_accent(get: &dyn Fn(&str) -> Option<Value>) -> Option<String> {
    let text = |v: Option<Value>| v.and_then(|v| v.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty());
    let mut monitors: Vec<(String, String)> = get("@monitors").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    if let Some(first) = text(get("theme.wallpaper_monitor")) {
        // stable: the others keep their order
        monitors.sort_by_key(|(connector, _)| *connector != first);
    }
    let of_monitor = |id: &str| {
        let on = |key: &str| get(&format!("@{id}/{key}")).filter(|v| !v.is_null()).or_else(|| get(key));
        let slideshow = on("wallpaper.slideshow").and_then(|v| v.as_bool()).unwrap_or(false);
        let shown = if slideshow { text(get(&format!("@{id}/wallpaper.shown"))) } else { None };
        shown.or_else(|| text(on("wallpaper.path"))).and_then(|p| accent_of(p.as_ref()))
    };
    monitors.iter().find_map(|(_, id)| of_monitor(id)).or_else(|| text(get("wallpaper.path")).and_then(|p| accent_of(p.as_ref())))
}

/// colours with a meaning (danger, attention, the hues of charts): the wallpaper never changes them
const KEPT: [&str; 6] = ["red", "gold", "green", "teal", "blue", "violet"];
/// the quiet side of the accent, when a theme names it, and how colourful it gets: more than a grey, less than the accent
const SOFT: [(&str, f64); 3] = [("accent-ink", 0.05), ("accent-soft", 0.055), ("accent-soft-ink", 0.04)];

/// Paint a theme's `colors` with the wallpaper's `source`: the accent and its quiet side always, with `all` the greys too, `strength` 0..1.
/// A grey keeps its brightness exactly, so text stays as readable as the theme made it; the accent is made light (or dark, on
/// a light theme) enough to stand out from every surface. A grey picture has no colour to give and changes nothing.
pub fn paint(colors: &mut BTreeMap<String, String>, source: &str, all: bool, strength: f64) {
    let Some((_, chroma, hue)) = rgb(source).map(lch) else { return };
    if chroma < 0.02 {
        return;
    }
    let lum = |c: Option<&String>| c.and_then(|c| rgb(c)).map(luminance);
    let grounds: Vec<f64> = ["well", "sheet", "paper", "button", "raised"].iter().filter_map(|k| lum(colors.get(*k))).collect();
    let dark = lum(colors.get("well")).unwrap_or(0.0) < 0.18;
    if all {
        for (token, c) in colors.iter_mut() {
            if token.starts_with("accent") || KEPT.contains(&token.trim_end_matches("-bright")) {
                continue;
            }
            // #rgb and #rrggbb; one with transparency stays as the theme has it
            if let Some(old) = rgb(c) {
                let (l, own, _) = lch(old);
                // less in the lightest: tinted text soon looks dirty
                let tint = strength * if l > 0.6 { 0.04 } else { 0.07 };
                *c = with_luminance(luminance(old), tint.max(own * (1.0 - strength)), hue);
            }
        }
    }
    for (token, most) in SOFT {
        if let Some(old) = colors.get(token).and_then(|c| rgb(c)) {
            colors.insert(token.into(), with_luminance(luminance(old), most.min(chroma), hue));
        }
    }
    let chroma = chroma.clamp(0.07, 0.15);
    // brightness as the eye sees it, in steps away from the surfaces until it reads on all of them
    let mut l: f64 = if dark { 0.80 } else { 0.48 };
    let accent = loop {
        let c = in_gamut(l, chroma, hue);
        let y = luminance(c);
        if !(0.05..0.98).contains(&l) || grounds.iter().all(|g| (y.max(*g) + 0.05) / (y.min(*g) + 0.05) >= 4.6) {
            break c;
        }
        l += if dark { 0.01 } else { -0.01 };
    };
    colors.insert("accent".into(), hex8(accent));
}

fn rgb(c: &str) -> Option<[f64; 3]> {
    let s = c.strip_prefix('#').filter(|s| s.is_ascii())?;
    let at = |i: usize, n: usize| u8::from_str_radix(&s[i * n..(i + 1) * n], 16).ok().map(|v| if n == 1 { v * 17 } else { v } as f64 / 255.0);
    let n = match s.len() { 3 => 1, 6 => 2, _ => return None };
    Some([at(0, n)?, at(1, n)?, at(2, n)?])
}

fn hex8(c: [f64; 3]) -> String {
    hex(c.map(|v| (v * 255.0) as f32))
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// WCAG relative luminance
fn luminance(c: [f64; 3]) -> f64 {
    let [r, g, b] = c.map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// OKLCH (lightness 0..1, chroma, hue in radians): equal steps look equal, and a hue stays itself when it gets darker
fn lch(c: [f64; 3]) -> (f64, f64, f64) {
    let [r, g, b] = c.map(linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, a.hypot(b), b.atan2(a))
}

/// linear light, outside 0..1 when a screen cannot show the colour
fn from_lch(l: f64, c: f64, h: f64) -> [f64; 3] {
    let (a, b) = (c * h.cos(), c * h.sin());
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z,
    ]
}

/// the colour with as much of the chroma as a screen can show
fn in_gamut(l: f64, mut c: f64, h: f64) -> [f64; 3] {
    let fits = |v: &[f64; 3]| v.iter().all(|v| (-1e-4..=1.0001).contains(v));
    let mut v = from_lch(l, c, h);
    while !fits(&v) && c > 0.0005 {
        c *= 0.95;
        v = from_lch(l, c, h);
    }
    v.map(|v| v.clamp(0.0, 1.0)).map(|v| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 })
}

/// `#rrggbb` of this hue exactly as bright as `target`
fn with_luminance(target: f64, chroma: f64, hue: f64) -> String {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if luminance(in_gamut(mid, chroma, hue)) < target { lo = mid } else { hi = mid }
    }
    hex8(in_gamut((lo + hi) / 2.0, chroma, hue))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_way_there_and_back() {
        for c in ["#080808", "#3a7bd5", "#f2f2f2", "#ffcc00", "#7a1020"] {
            let (l, ch, h) = lch(rgb(c).unwrap());
            assert_eq!(hex8(in_gamut(l, ch, h)), c);
        }
        assert_eq!(rgb("#fff"), rgb("#ffffff"));
        assert_eq!((rgb("#80ffffff"), rgb("red"), rgb("#ёё")), (None, None, None));
    }

    #[test]
    fn a_grey_picture_and_a_meaningful_colour_change_nothing() {
        let theme: BTreeMap<String, String> = [("well", "#080808"), ("ink", "#d8d8d8"), ("red", "#e2342a"), ("gold-bright", "#dbb878"), ("accent", "#f2f2f2")]
            .map(|(k, v)| (k.to_string(), v.to_string())).into();
        let mut c = theme.clone();
        paint(&mut c, "#646464", true, 1.0);
        assert_eq!(c, theme);
        paint(&mut c, "#3a7bd5", true, 1.0);
        assert_eq!((&c["red"], &c["gold-bright"]), (&theme["red"], &theme["gold-bright"]));
        assert!(c["well"] != theme["well"] && c["ink"] != theme["ink"] && c["accent"] != theme["accent"], "{c:?}");
        let mut only = theme.clone();
        paint(&mut only, "#3a7bd5", false, 1.0);
        assert_eq!((&only["well"], &only["ink"]), (&theme["well"], &theme["ink"]));
        assert_eq!(only["accent"], c["accent"]);
    }

    #[test]
    fn the_quiet_side_of_the_accent_stays_readable_on_any_picture() {
        let dark = [("well", "#0b0f0b"), ("paper", "#121712"), ("raised", "#262d26"), ("accent", "#9fd3a0"), ("accent-ink", "#19371b"), ("accent-soft", "#384b38"), ("accent-soft-ink", "#d4ecd4")];
        let light = [("well", "#ffffff"), ("paper", "#f7fbf4"), ("raised", "#e2e8de"), ("accent", "#3b6939"), ("accent-ink", "#ffffff"), ("accent-soft", "#bcf0b4"), ("accent-soft-ink", "#0f2a10")];
        for theme in [dark, light] {
            for source in ["#ff0000", "#ffee00", "#00ff30", "#0040ff", "#c000ff", "#3a7bd5", "#6b6660", "#f4e9d8", "#0a1020"] {
                for all in [true, false] {
                    let mut c: BTreeMap<String, String> = theme.map(|(k, v)| (k.to_string(), v.to_string())).into();
                    paint(&mut c, source, all, 1.0);
                    let far = |a: &str, b: &str| {
                        let (a, b) = (luminance(rgb(&c[a]).unwrap()), luminance(rgb(&c[b]).unwrap()));
                        (a.max(b) + 0.05) / (a.min(b) + 0.05)
                    };
                    assert!(far("accent-ink", "accent") >= 4.5, "{source}: {c:?}");
                    assert!(far("accent-soft-ink", "accent-soft") >= 4.5, "{source}: {c:?}");
                }
            }
        }
    }

    #[test]
    fn the_monitor_that_is_asked_for_comes_first_and_a_missing_picture_is_skipped() {
        let dir = std::env::temp_dir().join(format!("kvarts-palette-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let picture = |name: &str, c: [u8; 3]| {
            let f = dir.join(name);
            // a PNG whatever the name says
            image::RgbImage::from_pixel(8, 8, image::Rgb(c)).save_with_format(&f, image::ImageFormat::Png).unwrap();
            f.to_str().unwrap().to_string()
        };
        let (red, blue, green) = (picture("red.png", [200, 30, 30]), picture("blue.jpg", [30, 60, 200]), picture("green.png", [30, 160, 40]));
        let base = vec![
            ("@monitors", json!([["DP-1", "a"], ["DP-2", "b"], ["DP-3", "c"]])),
            ("wallpaper.path", json!("/nowhere/gone.webp")),
            ("@b/wallpaper.path", json!(red)),
            ("@c/wallpaper.path", json!(blue)),
        ];
        let ask = |more: &[(&str, Value)]| wallpaper_accent(&|k| more.iter().chain(base.iter()).find(|p| p.0 == k).map(|p| p.1.clone()));
        assert_eq!(ask(&[]).as_deref(), Some("#c81e1e"), "the first monitor's picture is gone");
        assert_eq!(ask(&[("theme.wallpaper_monitor", json!("DP-3"))]).as_deref(), Some("#1e3cc8"));
        assert_eq!(ask(&[("theme.wallpaper_monitor", json!("HDMI-A-9"))]).as_deref(), Some("#c81e1e"), "it is not connected");
        let shown = ("@b/wallpaper.shown", json!(green));
        assert_eq!(ask(&[shown.clone()]).as_deref(), Some("#c81e1e"), "left from a slideshow that is off");
        assert_eq!(ask(&[shown, ("@b/wallpaper.slideshow", json!(true))]).as_deref(), Some("#1ea028"));
        assert_eq!(wallpaper_accent(&|_| None), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tones_say_where_the_picture_is_bright() {
        let image = image::RgbImage::from_fn(200, 100, |x, _| if x < 100 { image::Rgb([0, 0, 0]) } else { image::Rgb([255, 255, 255]) });
        let t = tones(&image.into());
        assert_eq!(t.len(), 1024);
        assert_eq!((t[0], t[31], t[1023 - 31], t[1023]), (0, 255, 0, 255));
    }

    #[test]
    fn the_biggest_group_dominates_and_the_vivid_one_is_the_accent() {
        // mostly grey, a little red
        let mut px = vec![[100u8, 100, 100]; 90];
        px.extend(vec![[220u8, 30, 30]; 10]);
        let p = of_pixels(&px).unwrap();
        assert_eq!(p["dominant"], "#646464");
        assert_eq!(p["accent"], "#dc1e1e");
    }

    #[test]
    fn a_grey_picture_has_the_dominant_colour_as_accent() {
        let px = vec![[128u8, 128, 128]; 50];
        let p = of_pixels(&px).unwrap();
        assert_eq!(p["accent"], p["dominant"]);
        assert_eq!(p["light"], "#808080");
    }

    #[test]
    fn light_and_dark_are_the_ends_of_the_range() {
        let mut px = vec![[0u8, 0, 0]; 10];
        px.extend(vec![[255u8, 255, 255]; 10]);
        let p = of_pixels(&px).unwrap();
        assert_eq!((p["dark"].as_str(), p["light"].as_str()), (Some("#000000"), Some("#ffffff")));
        assert!(of_pixels(&[]).is_none());
    }
}
