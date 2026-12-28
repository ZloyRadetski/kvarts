//! kvarts-deco — turns a window-frame package (Frame.qml + Button.qml) into an Aurorae SVG theme.
//!
//! Why: KWin draws QML (Aurorae v1) decorations from a picture rendered on a 10 ms timer that every
//! size change restarts, and stretches the last picture to the new size meanwhile — so a frame looks
//! like it scales while a window is resized quickly. SVG themes (Aurorae v2) are painted by KWin
//! itself, every frame, from nine slices whose corners never stretch.
//!
//! So the package's QML is rendered once, offscreen, to PNG slices (shell/deco/render.qml) and put
//! into `decoration.svg` + one SVG per button + the theme's rc file.
//!
//! ```text
//! kvarts-deco src=PKG out=THEME_DIR name=ID title_h=30 border=1 radius=10 btn_size=18 btn_gap=4
//!             align=left show_title=true icons=always cut=0 buttons=menu||minimize,maximize,close grab=8
//!             p_paper=#.. p_well=#.. p_ink=#.. p_faint=#.. p_line=#.. p_accent=#.. p_red=#.. p_raised=#..
//!             parts=slider.track=8:…   (the style of the rice, `Style::to_line`; packages read it as pal.style)
//!             [renderer=DIR]   (folder with render.qml and stub/; default: next to the Kvarts data)
//! ```
use anyhow::{bail, Context, Result};
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// pictures are rendered this many times larger than their size in the theme (sharp on HiDPI)
const SCALE: u32 = 2;
/// size of the stretchable middle of the reference frame, px
const MID: u32 = 32;

struct Args(BTreeMap<String, String>);
impl Args {
    fn s(&self, k: &str, d: &str) -> String {
        self.0.get(k).cloned().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string())
    }
    fn n(&self, k: &str, d: i64) -> i64 {
        self.0.get(k).and_then(|v| v.split('.').next()?.parse().ok()).unwrap_or(d)
    }
}

/// a button of the layout → (Aurorae file name, KWin's layout letter)
fn button(kind: &str) -> Option<(&'static str, char)> {
    Some(match kind {
        "close" => ("close", 'X'),
        "minimize" => ("minimize", 'I'),
        "maximize" => ("maximize", 'A'),
        "pin" => ("alldesktops", 'S'),
        "above" => ("keepabove", 'F'),
        "below" => ("keepbelow", 'B'),
        "shade" => ("shade", 'L'),
        "help" => ("help", 'H'),
        "appmenu" => ("appmenu", 'N'),
        _ => return None,
    })
}

/// the nine slices of a frame `w`×`h` with corners `cw`, title `th`, bottom `bh`
fn slices(prefix: &str, w: u32, h: u32, cw: u32, th: u32, bh: u32) -> Vec<Json> {
    let (xs, ys) = ([(0, cw), (cw, w - 2 * cw), (w - cw, cw)], [(0, th), (th, h - th - bh), (h - bh, bh)]);
    let names = [["topleft", "top", "topright"], ["left", "center", "right"], ["bottomleft", "bottom", "bottomright"]];
    let mut v = vec![];
    for (r, (y, sh)) in ys.iter().enumerate() {
        for (c, (x, sw)) in xs.iter().enumerate() {
            v.push(json!({ "id": format!("{prefix}-{}", names[r][c]), "x": x, "y": y, "w": sw, "h": sh }));
        }
    }
    v
}

/// an SVG holding each picture as an element with its id, stacked so none overlap
fn svg(items: &[(String, u32, u32, PathBuf)], hints: &[String]) -> Result<String> {
    let width = items.iter().map(|i| i.1).max().unwrap_or(1).max(1);
    let mut body = String::new();
    let mut y = 0;
    for (id, w, h, png) in items {
        let data = std::fs::read(png).with_context(|| format!("{} was not rendered", png.display()))?;
        body.push_str(&format!(
            "  <image id=\"{id}\" x=\"0\" y=\"{y}\" width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"none\" xlink:href=\"data:image/png;base64,{}\"/>\n",
            kvarts_proto::base64::encode(&data)
        ));
        y += h + 2;
    }
    for hint in hints {
        body.push_str(&format!("  <rect id=\"{hint}\" x=\"0\" y=\"{y}\" width=\"1\" height=\"1\" fill=\"none\"/>\n"));
        y += 3;
    }
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{width}\" height=\"{y}\" viewBox=\"0 0 {width} {y}\">\n{body}</svg>\n"
    ))
}

/// the one-line style of the parts → the tree QML packages know as `Style.data`, colours as Qt writes them (`#aarrggbb`)
fn parts(line: &str) -> Json {
    let mut out = serde_json::Map::new();
    'values: for (key, v) in line.split(':').filter_map(|p| p.split_once('=')) {
        let v = match v.strip_prefix('#') {
            Some(h) if h.len() == 8 && h.is_ascii() => json!(format!("#{}{}", &h[6..], &h[..6])),
            _ => serde_json::from_str(v).unwrap_or_else(|_| json!(v)),
        };
        let mut path: Vec<&str> = key.split('.').collect();
        let name = path.pop().unwrap_or_default();
        let mut at = &mut out;
        for p in path {
            match at.entry(p).or_insert_with(|| json!({})).as_object_mut() {
                Some(m) => at = m,
                None => continue 'values,
            }
        }
        at.insert(name.into(), v);
    }
    Json::Object(out)
}

/// `#rrggbb` → `r,g,b` for KConfig (alpha 0 when hidden)
fn kcolor(hex: &str, visible: bool) -> String {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    if visible { format!("{},{},{}", p(0), p(2), p(4)) } else { format!("{},{},{},0", p(0), p(2), p(4)) }
}

fn renderer_dir(a: &Args) -> PathBuf {
    if let Some(r) = a.0.get("renderer") {
        return r.into();
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    [data.join("kvarts/deco"), "/usr/local/share/kvarts/deco".into(), "/usr/share/kvarts/deco".into()]
        .into_iter()
        .find(|d| d.join("render.qml").is_file())
        .unwrap_or_else(|| data.join("kvarts/deco"))
}

fn qml_tool() -> PathBuf {
    for c in ["/usr/lib/qt6/bin/qml", "/usr/bin/qml6", "/usr/lib/qt/bin/qml"] {
        if Path::new(c).is_file() {
            return c.into();
        }
    }
    "qml6".into()
}

/// a fresh 0700 work folder inside the user's own runtime (or cache) folder, never a guessable /tmp name
fn private_tmp() -> Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("no runtime or cache folder")?
        .join("kvarts-deco");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&base)?;
    let me = std::fs::metadata("/proc/self")?.uid();
    let m = std::fs::symlink_metadata(&base)?;
    if !m.is_dir() || m.uid() != me {
        bail!("{} is not our own folder", base.display());
    }
    for n in 0..100 {
        let d = base.join(format!("{}-{n}", std::process::id()));
        match std::fs::DirBuilder::new().mode(0o700).create(&d) {
            Ok(()) => return Ok(d),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // a leftover of a run that died
                let _ = std::fs::remove_dir_all(&d);
            }
            Err(e) => return Err(e.into()),
        }
    }
    bail!("cannot create a work folder")
}

fn run(a: &Args) -> Result<()> {
    let src = PathBuf::from(a.s("src", ""));
    let out = PathBuf::from(a.s("out", ""));
    let name = a.s("name", "kvarts-deco-a");
    if !src.join("Frame.qml").is_file() || !src.join("Button.qml").is_file() {
        bail!("{} has no Frame.qml / Button.qml", src.display());
    }
    if out.as_os_str().is_empty() {
        bail!("out= is missing");
    }
    let th = a.n("title_h", 30).clamp(8, 200) as u32;
    let side = a.n("border", 1).clamp(0, 40) as u32;
    let radius = a.n("radius", 0).clamp(0, 64) as u32;
    // cut corners: the QML draws a square frame, kwin/frame takes the corners off when it paints
    let cut = a.n("cut", 0) != 0 && radius > 0;
    let btn = a.n("btn_size", 18).clamp(6, 96) as u32;
    let gap = a.n("btn_gap", 4).clamp(0, 64) as u32;
    let show_title = a.s("show_title", "true") == "true";
    let p = |k: &str, d: &str| a.s(&format!("p_{k}"), d);

    // reference frame: corners hold the rounding, the title is the whole top row
    let cw = radius.max(side).max(1);
    let bh = radius.max(side).max(1);
    let (w, h) = (2 * cw + MID, th + MID + bh);

    let tmp = private_tmp()?;

    let mut frames = vec![];
    let mut frame_items: Vec<(String, u32, u32, PathBuf)> = vec![];
    for (prefix, act) in [("decoration", true), ("decoration-inactive", false)] {
        let sl = slices(prefix, w, h, cw, th, bh);
        for s in &sl {
            let (Some(id), Some(sw), Some(sh)) = (s["id"].as_str(), s["w"].as_u64(), s["h"].as_u64()) else { bail!("bad slice description: {s}") };
            let (id, sw, sh) = (id.to_string(), sw as u32, sh as u32);
            frame_items.push((id.clone(), sw, sh, tmp.join(format!("{id}.png"))));
        }
        // the whole frame too, for Kvarts' own KWin plugin (kwin/frame), which slices it itself
        let mut sl = sl;
        sl.push(json!({ "id": if act { "frame-active" } else { "frame-inactive" }, "x": 0, "y": 0, "w": w, "h": h }));
        frames.push(json!({ "act": act, "max": false, "w": w, "h": h, "slices": sl }));
    }
    // maximized: KWin draws only the centre, stretched over the title bar → the middle of the title row
    for (prefix, act) in [("decoration-maximized", true), ("decoration-maximized-inactive", false)] {
        let id = format!("{prefix}-center");
        frame_items.push((id.clone(), MID, th, tmp.join(format!("{id}.png"))));
        let whole = if act { "frame-max-active" } else { "frame-max-inactive" };
        frames.push(json!({ "act": act, "max": true, "w": w, "h": h, "slices": [
            { "id": id, "x": cw, "y": 0, "w": MID, "h": th },
            { "id": whole, "x": 0, "y": 0, "w": w, "h": th },
        ] }));
    }

    // buttons used by the layout, in every state Aurorae knows
    // LEFT|CENTRE|RIGHT, comma lists
    let layout = a.s("buttons", "||minimize,maximize,close");
    let kinds: Vec<&str> = layout.split([',', '|']).map(str::trim).filter(|k| button(k).is_some()).collect();
    let states: [(&str, bool, bool, bool, bool); 8] = [
        // (state, active window, hovered, pressed, enabled)
        ("active", true, false, false, true),
        ("hover", true, true, false, true),
        ("pressed", true, true, true, true),
        ("deactivated", true, false, false, false),
        ("inactive", false, false, false, true),
        ("hover-inactive", false, true, false, true),
        ("pressed-inactive", false, true, true, true),
        ("deactivated-inactive", false, false, false, false),
    ];
    let mut buttons = vec![];
    let mut button_files: BTreeMap<&str, Vec<(String, u32, u32, PathBuf)>> = BTreeMap::new();
    for kind in &kinds {
        let Some((file, _)) = button(kind) else { continue };
        let mut variants = vec![(file, false)];
        if *kind == "maximize" {
            variants.push(("restore", true));
        }
        for (file, max) in variants {
            for (state, act, hov, pr, en) in states {
                let png = format!("{file}-{state}");
                buttons.push(json!({ "name": png, "kind": kind, "act": act, "max": max, "hovered": hov, "pressed": pr, "enabled": en, "size": btn }));
                button_files.entry(file).or_default().push((format!("{state}-center"), btn, btn, tmp.join(format!("{png}.png"))));
            }
        }
    }

    let jobs = json!({
        "src": src, "out": tmp, "scale": SCALE,
        "pal": {
            "paper": p("paper", "#18181b"), "well": p("well", "#111113"), "ink": p("ink", "#d6d6db"), "faint": p("faint", "#70707a"),
            "line": p("line", "#34343a"), "accent": p("accent", "#e2342a"), "red": p("red", "#e2342a"), "raised": p("raised", "#27272b"),
            "radius": if cut { 0 } else { radius }, "border": side, "titleHeight": th, "buttonSize": btn, "gap": gap, "icons": a.s("icons", "always")
        },
        "style": a.0.get("parts").filter(|l| !l.is_empty()).map(|l| parts(l)),
        "frames": frames, "buttons": buttons,
    });
    let jobs_file = tmp.join("jobs.json");
    std::fs::write(&jobs_file, serde_json::to_string(&jobs)?)?;

    let r = renderer_dir(a);
    // the software backend cannot grab items offscreen; the default (RHI) one can, also on llvmpipe
    let outp = std::process::Command::new("timeout")
        .arg("60")
        .arg(qml_tool())
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QML_XHR_ALLOW_FILE_READ", "1")
        // Qt logs to the journal when stderr is not a terminal; the result line must reach us
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .arg("-I")
        .arg(r.join("stub"))
        .arg(r.join("render.qml"))
        .arg("--")
        .arg(&jobs_file)
        .output()
        .context("cannot run the qml tool (qt6-declarative)")?;
    let log = String::from_utf8_lossy(&outp.stderr).to_string() + &String::from_utf8_lossy(&outp.stdout);
    if !log.contains("KD_DONE failed=0") {
        bail!("rendering {} failed:\n{}", src.display(), log.lines().filter(|l| l.contains("KD") || l.contains("rror")).collect::<Vec<_>>().join("\n"));
    }

    // the theme
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out)?;
    let hints: Vec<String> = ["decoration", "decoration-inactive", "decoration-maximized", "decoration-maximized-inactive"]
        .iter()
        .map(|p| format!("{p}-hint-stretch-borders"))
        .collect();
    std::fs::write(out.join("decoration.svg"), svg(&frame_items, &hints)?)?;
    for (file, items) in &button_files {
        std::fs::write(out.join(format!("{file}.svg")), svg(items, &[])?)?;
    }
    let align = match a.s("align", "left").as_str() {
        "center" => "Center",
        "right" => "Right",
        _ => "Left",
    };
    let edge = side.max(6);
    let rc = format!(
        "[General]\nActiveTextColor={}\nInactiveTextColor={}\nTitleAlignment={align}\nTitleVerticalAlignment=Center\nAnimation=0\nShadow=false\n\n\
         [Layout]\nBorderLeft={side}\nBorderRight={side}\nBorderBottom={side}\nBorderTop=0\n\
         TitleEdgeTop=0\nTitleEdgeBottom=0\nTitleEdgeLeft={edge}\nTitleEdgeRight={edge}\n\
         TitleEdgeTopMaximized=0\nTitleEdgeBottomMaximized=0\nTitleEdgeLeftMaximized=4\nTitleEdgeRightMaximized=4\n\
         TitleBorderLeft=10\nTitleBorderRight=10\nTitleHeight={th}\n\
         ButtonWidth={btn}\nButtonHeight={btn}\nButtonSpacing={gap}\nButtonMarginTop={m}\nButtonMarginTopMaximized={m}\nExplicitButtonSpacer={btn}\n\
         PaddingTop=0\nPaddingBottom=0\nPaddingLeft=0\nPaddingRight=0\n",
        kcolor(&p("ink", "#d6d6db"), show_title),
        kcolor(&p("faint", "#70707a"), show_title),
        m = th.saturating_sub(btn) / 2,
    );
    std::fs::write(out.join(format!("{name}rc")), rc)?;
    std::fs::write(
        out.join("metadata.desktop"),
        format!("[Desktop Entry]\nName=Kvarts\nComment=Generated by kvarts-deco from {}\nX-KDE-PluginInfo-Name={name}\nX-KDE-PluginInfo-License=GPL\n", src.display()),
    )?;
    // pictures + description for Kvarts' own KWin plugin
    std::fs::create_dir_all(out.join("buttons"))?;
    for f in ["frame-active", "frame-inactive", "frame-max-active", "frame-max-inactive"] {
        std::fs::copy(tmp.join(format!("{f}.png")), out.join(format!("{f}.png")))?;
    }
    for b in &buttons {
        let n = b["name"].as_str().unwrap_or_default();
        std::fs::copy(tmp.join(format!("{n}.png")), out.join(format!("buttons/{n}.png")))?;
    }
    let group = |i: usize| -> Vec<String> {
        layout.split('|').nth(i).unwrap_or("").split(',').map(str::trim).filter(|k| !k.is_empty()).map(String::from).collect()
    };
    let desc = json!({
        "scale": SCALE, "title_h": th, "border": side, "radius": radius, "cut": cut, "corner": cw, "bottom": bh,
        "btn_size": btn, "btn_gap": gap, "edge": edge, "grab": a.n("grab", 8).clamp(0, 48),
        "pin_width": a.n("pin_width", 0).clamp(0, 12), "pin_color": a.s("pin_color", ""),
        "align": a.s("align", "left"), "show_title": show_title,
        "ink": p("ink", "#d6d6db"), "faint": p("faint", "#70707a"),
        "left": group(0), "center": group(1), "right": group(2),
    });
    std::fs::write(out.join("kvarts.json"), serde_json::to_string_pretty(&desc)?)?;
    let _ = std::fs::remove_dir_all(&tmp);
    println!("ok {}", out.display());
    Ok(())
}

fn main() {
    let args = Args(std::env::args().skip(1).filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect());
    if let Err(e) = run(&args) {
        eprintln!("kvarts-deco: {e:#}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_style_line_becomes_a_tree() {
        let t = parts("button.radius=0.6:quiet.hover.fill=#24242480:slider.thumb=round:slider.ticks=true");
        assert_eq!(t, json!({ "button": { "radius": 0.6 }, "quiet": { "hover": { "fill": "#80242424" } }, "slider": { "thumb": "round", "ticks": true } }));
        assert_eq!(parts("a=1:a.b=2"), json!({ "a": 1 }));
    }

    #[test]
    fn nine_slices_cover_the_frame() {
        let s = slices("decoration", 56, 70, 12, 30, 8);
        assert_eq!(s.len(), 9);
        let area: u64 = s.iter().map(|x| x["w"].as_u64().unwrap() * x["h"].as_u64().unwrap()).sum();
        assert_eq!(area, 56 * 70);
        assert_eq!(s[4]["id"], "decoration-center");
        assert_eq!((s[8]["x"].as_u64(), s[8]["y"].as_u64()), (Some(44), Some(62)));
    }

    #[test]
    fn colors() {
        assert_eq!(kcolor("#d6d6db", true), "214,214,219");
        assert_eq!(kcolor("#d6d6db", false), "214,214,219,0");
    }

    fn args(p: &[(&str, &str)]) -> Args {
        Args(p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    #[test]
    fn args_strings_fall_back_when_missing_or_empty() {
        let a = args(&[("a", "x"), ("e", "")]);
        assert_eq!(a.s("a", "d"), "x");
        assert_eq!(a.s("e", "d"), "d");
        assert_eq!(a.s("none", "d"), "d");
    }

    #[test]
    fn args_numbers_drop_the_fraction_and_fall_back_on_junk() {
        let a = args(&[("i", "12"), ("f", "12.9"), ("n", "-3"), ("j", "abc"), ("e", ""), ("dot", ".5")]);
        assert_eq!(a.n("i", 0), 12);
        assert_eq!(a.n("f", 0), 12);
        assert_eq!(a.n("n", 0), -3);
        assert_eq!(a.n("j", 7), 7);
        assert_eq!(a.n("e", 7), 7);
        assert_eq!(a.n("dot", 7), 7);
        assert_eq!(a.n("none", 9), 9);
    }

    #[test]
    fn every_button_has_a_distinct_file_and_layout_letter() {
        let kinds = ["close", "minimize", "maximize", "pin", "above", "below", "shade", "help", "appmenu"];
        let mut files = std::collections::BTreeSet::new();
        let mut letters = std::collections::BTreeSet::new();
        for k in kinds {
            let (f, l) = button(k).unwrap_or_else(|| panic!("{k}"));
            assert!(files.insert(f) && letters.insert(l), "{k} repeats");
        }
        assert_eq!(button("close"), Some(("close", 'X')));
        assert_eq!(button("pin"), Some(("alldesktops", 'S')));
        assert!(button("").is_none() && button("Close").is_none() && button("spacer").is_none());
    }

    #[test]
    fn slices_name_them_row_by_row_and_never_overlap() {
        let s = slices("p", 100, 80, 10, 20, 6);
        let names: Vec<_> = s.iter().map(|x| x["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(names[0], "p-topleft");
        assert_eq!(names[2], "p-topright");
        assert_eq!(names[3], "p-left");
        assert_eq!(names[8], "p-bottomright");
        // the middle takes what the edges leave
        assert_eq!((s[4]["x"].as_u64(), s[4]["y"].as_u64(), s[4]["w"].as_u64(), s[4]["h"].as_u64()), (Some(10), Some(20), Some(80), Some(54)));
        // edges of neighbours meet exactly
        for r in 0..3 {
            assert_eq!(s[r * 3]["x"].as_u64().unwrap() + s[r * 3]["w"].as_u64().unwrap(), s[r * 3 + 1]["x"].as_u64().unwrap());
            assert_eq!(s[r * 3 + 1]["x"].as_u64().unwrap() + s[r * 3 + 1]["w"].as_u64().unwrap(), s[r * 3 + 2]["x"].as_u64().unwrap());
        }
        for c in 0..3 {
            assert_eq!(s[c]["y"].as_u64().unwrap() + s[c]["h"].as_u64().unwrap(), s[3 + c]["y"].as_u64().unwrap());
            assert_eq!(s[3 + c]["y"].as_u64().unwrap() + s[3 + c]["h"].as_u64().unwrap(), s[6 + c]["y"].as_u64().unwrap());
        }
    }

    #[test]
    fn the_reference_frame_has_the_stretchable_middle() {
        assert_eq!(MID, 32);
        assert_eq!(SCALE, 2);
        let s = slices("d", 2 * 10 + MID, 20 + MID + 6, 10, 20, 6);
        assert_eq!(s[4]["w"], MID);
        assert_eq!(s[4]["h"], MID);
    }

    #[test]
    fn colors_cope_with_short_and_bad_input() {
        assert_eq!(kcolor("d6d6db", true), "214,214,219");
        assert_eq!(kcolor("#000000", true), "0,0,0");
        assert_eq!(kcolor("#ffffff", false), "255,255,255,0");
        assert_eq!(kcolor("#12", true), "18,0,0");
        assert_eq!(kcolor("", true), "0,0,0");
        assert_eq!(kcolor("#zzzzzz", true), "0,0,0");
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-deco-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn svg_stacks_pictures_and_hints_without_overlap() {
        let d = tmp("svg");
        let (a, b) = (d.join("a.png"), d.join("b.png"));
        std::fs::write(&a, b"foo").unwrap();
        std::fs::write(&b, b"f").unwrap();
        let out = svg(&[("one".into(), 10, 5, a), ("two".into(), 30, 7, b)], &["hint-a".into(), "hint-b".into()]).unwrap();
        assert!(out.starts_with("<?xml"));
        assert!(out.contains(r#"width="30" height="22" viewBox="0 0 30 22""#), "{out}");
        assert!(out.contains(r#"<image id="one" x="0" y="0" width="10" height="5""#));
        assert!(out.contains(r#"<image id="two" x="0" y="7" width="30" height="7""#));
        assert!(out.contains("base64,Zm9v\"") && out.contains("base64,Zg==\""));
        assert!(out.contains(r#"<rect id="hint-a" x="0" y="16""#));
        assert!(out.contains(r#"<rect id="hint-b" x="0" y="19""#));
        assert!(out.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn svg_of_nothing_is_a_valid_one_pixel_wide_document() {
        let out = svg(&[], &[]).unwrap();
        assert!(out.contains(r#"width="1" height="0""#));
    }

    #[test]
    fn a_picture_that_was_not_rendered_is_an_error_naming_it() {
        let e = svg(&[("x".into(), 1, 1, PathBuf::from("/nonexistent/kvarts/x.png"))], &[]).unwrap_err();
        assert!(e.to_string().contains("/nonexistent/kvarts/x.png"), "{e}");
    }

    #[test]
    fn the_renderer_argument_wins() {
        assert_eq!(renderer_dir(&args(&[("renderer", "/some/where")])), PathBuf::from("/some/where"));
    }

    #[test]
    fn the_renderer_is_found_in_the_data_home_first() {
        let d = tmp("render");
        std::fs::create_dir_all(d.join("kvarts/deco")).unwrap();
        std::fs::write(d.join("kvarts/deco/render.qml"), b"").unwrap();
        // the environment is shared by the tests of this process; only this test touches it
        let old = std::env::var_os("XDG_DATA_HOME");
        unsafe { std::env::set_var("XDG_DATA_HOME", &d) };
        let found = renderer_dir(&args(&[]));
        unsafe {
            match old {
                Some(o) => std::env::set_var("XDG_DATA_HOME", o),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
        assert_eq!(found, d.join("kvarts/deco"));
    }

    #[test]
    fn the_qml_tool_is_a_path_or_the_bare_name() {
        let q = qml_tool();
        assert!(q == PathBuf::from("qml6") || q.is_file());
    }
}
