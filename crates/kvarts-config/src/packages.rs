//! Packages: everything the user can swap — window frames, panels, notification styles, launchers,
//! animations, icon/cursor/sound themes, colour schemes, global themes, KWin effects.
//!
//! A package is a folder (or, for colour schemes and global themes, a file). Kvarts ships its own as
//! "built-in" (`$XDG_DATA_HOME/kvarts/builtin/<kind>`, `/usr/share/kvarts/<kind>`); what the user installs
//! goes to a user folder and can be removed again. Settings shows every kind as a gallery with previews
//! (`cards`), installs from a folder or an archive (`install`) and deletes user packages (`remove`).
use crate::i18n::tr_noop;
use crate::manifest::{self, Manifest};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// Kvarts' own folder kinds: `<root>/<id>/kvarts.toml` (+ preview.svg/png, + the payload), see `manifest`
pub const SHELL_KINDS: [&str; 25] = ["decorations", "panels", "panel-parts", "widgets", "extensions", "notifications", "launchers", "animations", "osd", "polkit", "session-menu", "clipboard", "shelves", "boot-splash", "greeter", "color-pickers", "file-pickers", "look-switchers", "switchers", "lockscreen", "snap", "overview", "recorder", "shortcuts", "weather"];

pub enum Pic {
    File(PathBuf),
    /// premultiplied RGBA
    Rgba { w: u32, h: u32, px: Vec<u8> },
}

#[derive(Default)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub pics: Vec<Pic>,
    pub swatches: Vec<String>,
    /// installed by the user (can be deleted)
    pub removable: bool,
    /// sound file a "play" button plays
    pub sample: Option<PathBuf>,
    pub author: String,
    /// why the package cannot run (it is skipped and the built-in one is used); shown on the card
    pub problem: Option<String>,
    /// whether this card represents a code package with manifest permissions (`SHELL_KINDS`)
    pub has_manifest: bool,
    /// permissions declared in `kvarts.toml`
    pub permissions: Vec<String>,
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}
pub fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(Into::into).unwrap_or_else(|| home().join(".local/share"))
}
fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(Into::into).unwrap_or_else(|| home().join(".config"))
}
fn sys_data_dirs() -> Vec<PathBuf> {
    std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
        .split(':')
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// where installs of this kind go
pub fn user_dir(kind: &str) -> PathBuf {
    match kind {
        "icons" | "cursors" => data_home().join("icons"),
        "sounds" => data_home().join("sounds"),
        "colorschemes" => data_home().join("color-schemes"),
        "themes" => config_home().join("kvarts/themes"),
        "kwin-effects" => data_home().join("kwin/effects"),
        "aurorae" => data_home().join("aurorae/themes"),
        "gtk" => data_home().join("themes"),
        "kvantum" => config_home().join("Kvantum"),
        "wallpapers" => data_home().join("wallpapers"),
        k => data_home().join("kvarts").join(k),
    }
}

/// (folder, built-in?) to look for packages of a Kvarts kind: the user's, Kvarts' own, then those inside the installed rices
/// (last, so that a rice never stands in for a package that is there without it; "built-in" = not removed one by one)
pub fn roots(kind: &str) -> Vec<(PathBuf, bool)> {
    let mut v = own_roots(kind);
    if SHELL_KINDS.contains(&kind) && !crate::rice::NO_CODE_KINDS.contains(&kind) {
        v.extend(crate::rice::folders(&own_roots("rices")).into_iter().map(|(r, _)| (r.join("packages").join(kind), true)).filter(|(p, _)| p.is_dir()));
    }
    v
}

fn own_roots(kind: &str) -> Vec<(PathBuf, bool)> {
    if let Some(p) = std::env::var_os("KVARTS_RICES_PATH").filter(|_| kind == "rices") {
        return std::env::split_paths(&p).map(|d| (d, true)).collect();
    }
    let mut v = vec![(user_dir(kind), false), (data_home().join("kvarts/builtin").join(kind), true)];
    v.extend(sys_data_dirs().into_iter().map(|d| (d.join("kvarts").join(kind), true)));
    v
}

/// folder of a Kvarts package that can run (a user one shadows a built-in one of the same id;
/// a user one that cannot run — newer API, wrong slot, broken manifest — falls through to the built-in)
pub fn find(kind: &str, id: &str) -> Option<PathBuf> {
    if !Manifest::valid_id(id) {
        return None;
    }
    roots(kind).into_iter().map(|(r, _)| r.join(id)).find(|p| Manifest::read(p).is_some_and(|m| m.problem(kind).is_none()))
}

/// every package of a Kvarts kind: (id, folder, built-in)
pub fn list(kind: &str) -> Vec<(String, PathBuf, bool)> {
    let mut out: Vec<(String, PathBuf, bool)> = vec![];
    for (root, builtin) in roots(kind) {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| manifest::is_package(p)).collect();
        es.sort();
        for p in es {
            let id = p.file_name().unwrap().to_string_lossy().to_string();
            if !out.iter().any(|(i, _, _)| *i == id) {
                out.push((id, p, builtin));
            }
        }
    }
    // `order = N` in the manifest sorts built-ins; then by name
    out.sort_by_key(|(id, p, _)| (Manifest::read(p).and_then(|m| m.order).unwrap_or(500), id.clone()));
    out
}

fn preview_of(dir: &Path) -> Vec<Pic> {
    ["preview.svg", "preview.png", "preview.jpg"].iter().map(|n| dir.join(n)).filter(|p| p.is_file()).take(1).map(Pic::File).collect()
}

/// the folders `cards(source)` reads, each with how many levels of subfolders matter; for watching
/// them. Keep in step with the scans below.
pub fn watch_dirs(source: &str) -> Vec<(PathBuf, usize)> {
    let at = |depth: usize, roots: Vec<(PathBuf, bool)>| roots.into_iter().map(|(p, _)| (p, depth)).collect::<Vec<_>>();
    let data = |sub: &str| {
        let mut v = vec![(data_home().join(sub), false)];
        v.extend(sys_data_dirs().into_iter().map(|d| (d.join(sub), true)));
        v
    };
    match source {
        "themes" => at(0, crate::theme::search_path().into_iter().map(|p| (p, false)).collect()),
        "icons" | "cursors" => at(2, icon_roots()),
        "sounds" => at(2, data("sounds")),
        "colorschemes" => at(0, data("color-schemes")),
        // a KDE wallpaper package keeps its pictures in contents/images
        "wallpapers" => {
            let mut v = vec![data_home().join("kvarts/builtin/wallpapers"), user_dir("wallpapers")];
            v.extend(sys_data_dirs().into_iter().flat_map(|d| [d.join("kvarts/wallpapers"), d.join("wallpapers")]));
            v.into_iter().map(|p| (p, 4)).collect()
        }
        "decorations" => {
            let mut v = at(2, roots(source));
            v.extend(at(1, aurorae_dirs()));
            v
        }
        "rices" => at(2, roots(source)),
        k if SHELL_KINDS.contains(&k) => at(2, roots(k)),
        _ => vec![],
    }
}

/// gallery for a source
pub fn cards(source: &str) -> Vec<Card> {
    let lang = crate::i18n::current().lang.clone();
    match source {
        "icons" => icon_cards(),
        "cursors" => cursor_cards(),
        "sounds" => sound_cards(),
        "colorschemes" => scheme_cards(&lang),
        "wallpapers" => wallpaper_cards(&lang),
        "rices" => rice_cards(&lang),
        k if SHELL_KINDS.contains(&k) => {
            let from_rice = rice_names(&lang);
            let show_breeze = k != "decorations" || crate::source::breeze_decoration_available();
            let mut v: Vec<Card> = list(k)
                .into_iter()
                .filter(|(id, _, _)| show_breeze || id != "breeze")
                .map(|(id, dir, builtin)| {
                    let m = Manifest::read(&dir).unwrap_or_default();
                    let name = m.name.get(&lang);
                    let problem = m.problem(k).map(|p| p.text(&lang));
                    let mut desc = m.description.as_ref().map(|d| d.get(&lang)).unwrap_or_default();
                    if let Some((_, rice)) = from_rice.iter().find(|(d, _)| dir.starts_with(d)) {
                        let from = crate::i18n::fill(&crate::i18n::catalog(&lang).tr("From the rice “{name}”."), &[("name", rice)]);
                        desc = if desc.is_empty() { from } else { format!("{from} {desc}") };
                    }
                    Card {
                        name: if name.is_empty() { id.clone() } else { name },
                        desc: match &problem {
                            Some(p) => crate::i18n::fill(&crate::i18n::catalog(&lang).tr("⚠ Won't run: {problem}"), &[("problem", p)]),
                            None => desc,
                        },
                        author: m.author.clone(),
                        pics: preview_of(&dir),
                        removable: !builtin,
                        problem,
                        has_manifest: true,
                        permissions: m.permissions.clone(),
                        id,
                        ..Default::default()
                    }
                })
                .collect();
            if k == "decorations" {
                v.extend(aurorae_cards());
            }
            v
        }
        _ => vec![],
    }
}

/// (folder, name) of every rice, to say where a package comes from
fn rice_names(lang: &str) -> Vec<(PathBuf, String)> {
    crate::rice::folders(&roots("rices"))
        .into_iter()
        .map(|(d, _)| {
            let name = Manifest::read(&d).map(|m| m.name.get(lang)).filter(|n| !n.is_empty());
            let name = name.unwrap_or_else(|| d.file_name().unwrap_or_default().to_string_lossy().to_string());
            (d, name)
        })
        .collect()
}

fn rice_cards(lang: &str) -> Vec<Card> {
    let t = crate::i18n::catalog(lang);
    let reg = crate::Registry::load();
    crate::rice::Rices::load()
        .list
        .into_iter()
        .map(|r| {
            // with file and line for one's own, which may be half written
            let said = if r.builtin { r.problems.clone() } else { crate::check::rice_said(&r.dir, &reg) };
            let problem = (!said.is_empty()).then(|| said.join("; "));
            let desc = r.manifest.description.as_ref().map(|d| d.get(lang)).unwrap_or_default();
            Card {
                name: r.name(lang),
                desc: problem.as_ref().map(|p| crate::i18n::fill(&t.tr("⚠ Not everything works: {problem}"), &[("problem", p)])).unwrap_or(desc),
                author: r.manifest.author.clone(),
                pics: preview_of(&r.dir),
                removable: !r.builtin,
                id: r.id,
                ..Default::default()
            }
        })
        .collect()
}

// ---- KDE Aurorae themes (KDE Store window decorations) ------------------------------------------

fn aurorae_dirs() -> Vec<(PathBuf, bool)> {
    let mut v = vec![(user_dir("aurorae"), false)];
    v.extend(sys_data_dirs().into_iter().map(|d| (d.join("aurorae/themes"), true)));
    v
}
fn desktop_name(dir: &Path, fallback: &str) -> String {
    for f in ["metadata.desktop", "metadata.json"] {
        let Ok(t) = std::fs::read_to_string(dir.join(f)) else { continue };
        if f.ends_with("json") {
            if let Some(n) = serde_json::from_str::<serde_json::Value>(&t).ok().and_then(|j| j["KPlugin"]["Name"].as_str().map(str::to_owned)) {
                return n;
            }
        } else if let Some(n) = t.lines().find_map(|l| l.strip_prefix("Name=")) {
            return n.trim().to_string();
        }
    }
    fallback.to_string()
}
pub fn aurorae_list() -> Vec<(String, PathBuf, bool)> {
    let mut out: Vec<(String, PathBuf, bool)> = vec![];
    for (root, builtin) in aurorae_dirs() {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let id = e.file_name().to_string_lossy().to_string();
            // kvarts-deco-a/b are Kvarts' own frame packages rendered by kvarts-wmdeco, not KDE Store themes
            let ok = (p.join("decoration.svg").exists() || p.join("decoration.svgz").exists()) && !id.starts_with("kvarts-deco-");
            if ok && !out.iter().any(|(i, _, _)| *i == id) {
                out.push((id, p, builtin));
            }
        }
    }
    out.sort();
    out
}
fn aurorae_cards() -> Vec<Card> {
    aurorae_list()
        .into_iter()
        .map(|(id, dir, builtin)| Card {
            name: desktop_name(&dir, &id),
            desc: "Aurorae (KDE)".into(),
            pics: preview_of(&dir),
            removable: !builtin,
            id: format!("aurorae:{id}"),
            ..Default::default()
        })
        .collect()
}

// ---- icon themes --------------------------------------------------------------------------------

fn icon_roots() -> Vec<(PathBuf, bool)> {
    let mut v = vec![(data_home().join("icons"), false), (home().join(".icons"), false)];
    v.extend(sys_data_dirs().into_iter().map(|d| (d.join("icons"), true)));
    v
}
fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            inside = l == format!("[{section}]");
            continue;
        }
        if inside {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}
fn themes_in(roots: &[(PathBuf, bool)], keep: &dyn Fn(&Path) -> bool) -> Vec<(String, PathBuf, bool)> {
    let mut out: Vec<(String, PathBuf, bool)> = vec![];
    for (root, builtin) in roots {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let id = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && !out.iter().any(|(i, _, _)| *i == id) && keep(&p) {
                out.push((id, p, *builtin));
            }
        }
    }
    out
}
fn theme_label(p: &Path, id: &str) -> (String, String) {
    let t = std::fs::read_to_string(p.join("index.theme")).unwrap_or_default();
    let name = ini_get(&t, "Icon Theme", "Name").or_else(|| ini_get(&t, "Sound Theme", "Name")).unwrap_or_else(|| id.to_string());
    let desc = ini_get(&t, "Icon Theme", "Comment").or_else(|| ini_get(&t, "Sound Theme", "Comment")).unwrap_or_default();
    (name, desc)
}
fn sort_cards(v: &mut [Card]) {
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
}

const ICON_SAMPLES: [&[&str]; 8] = [
    &["folder", "inode-directory"],
    &["user-home", "folder-home"],
    &["text-x-generic", "text-plain"],
    &["image-x-generic"],
    &["utilities-terminal", "terminal", "org.kde.konsole"],
    &["internet-web-browser", "web-browser", "firefox"],
    &["preferences-system", "systemsettings", "configure"],
    &["audio-x-generic"],
];

/// not the base themes, nor the ones `kvarts-look icons` puts over the chosen theme for KDE apps
pub fn icon_theme_shown(dir: &std::ffi::OsStr) -> bool {
    dir != "hicolor" && dir != "default" && !dir.to_string_lossy().starts_with("kvarts-overlay-")
}

fn icon_cards() -> Vec<Card> {
    let mut v: Vec<Card> = themes_in(&icon_roots(), &|p| {
        let t = std::fs::read_to_string(p.join("index.theme")).unwrap_or_default();
        ini_get(&t, "Icon Theme", "Directories").is_some_and(|d| !d.is_empty()) && p.file_name().is_some_and(icon_theme_shown)
    })
    .into_iter()
    .map(|(id, p, builtin)| {
        let (name, desc) = theme_label(&p, &id);
        Card { pics: icon_samples(&p, 6).into_iter().map(Pic::File).collect(), name, desc, removable: !builtin, id, ..Default::default() }
    })
    .collect();
    sort_cards(&mut v);
    v
}

/// a few recognisable icons of a theme, at about 48 px
pub fn icon_samples(theme: &Path, n: usize) -> Vec<PathBuf> {
    let t = std::fs::read_to_string(theme.join("index.theme")).unwrap_or_default();
    let mut dirs: Vec<(i64, String)> = ini_get(&t, "Icon Theme", "Directories")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let size: i64 = ini_get(&t, d, "Size").and_then(|s| s.parse().ok()).unwrap_or(48);
            let scalable = ini_get(&t, d, "Type").is_some_and(|s| s == "Scalable");
            (if scalable { 1 } else { (size - 48).abs() * 2 + i64::from(size < 48) }, d.to_string())
        })
        .collect();
    dirs.sort();
    let mut out = vec![];
    for alts in ICON_SAMPLES {
        'found: for name in alts.iter() {
            for (_, d) in &dirs {
                for ext in ["svg", "png"] {
                    let p = theme.join(d).join(format!("{name}.{ext}"));
                    if p.is_file() {
                        out.push(p);
                        break 'found;
                    }
                }
            }
        }
        if out.len() >= n {
            break;
        }
    }
    out
}

// ---- cursor themes ------------------------------------------------------------------------------

const CURSOR_SAMPLES: [&[&str]; 7] = [
    &["default", "left_ptr", "arrow"],
    &["pointer", "hand2", "pointing_hand", "hand1"],
    &["text", "xterm", "ibeam"],
    &["wait", "watch"],
    &["progress", "left_ptr_watch"],
    &["move", "fleur", "all-scroll", "size_all"],
    &["crosshair", "cross", "tcross"],
];

fn cursor_cards() -> Vec<Card> {
    let mut v: Vec<Card> = themes_in(&icon_roots(), &|p| p.join("cursors").is_dir())
        .into_iter()
        .map(|(id, p, builtin)| {
            let (name, desc) = theme_label(&p, &id);
            let pics = CURSOR_SAMPLES
                .iter()
                .filter_map(|alts| alts.iter().find_map(|n| xcursor_image(&p.join("cursors").join(n), 32)))
                .map(|(w, h, px)| Pic::Rgba { w, h, px })
                .collect();
            Card { pics, name, desc, removable: !builtin, id, ..Default::default() }
        })
        .collect();
    sort_cards(&mut v);
    v
}

/// first frame of an Xcursor file at the nominal size nearest `want`: (w, h, premultiplied RGBA)
pub fn xcursor_image(path: &Path, want: u32) -> Option<(u32, u32, Vec<u8>)> {
    let b = std::fs::read(path).ok()?;
    let u = |o: usize| -> Option<u32> { b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) };
    if b.get(0..4)? != b"Xcur" {
        return None;
    }
    let ntoc = u(12)? as usize;
    let mut best: Option<(u32, usize)> = None;
    for i in 0..ntoc.min(256) {
        let e = 16 + i * 12;
        let (ty, sub, pos) = (u(e)?, u(e + 4)?, u(e + 8)? as usize);
        if ty == 0xfffd_0002 && best.is_none_or(|(s, _)| sub.abs_diff(want) < s.abs_diff(want)) {
            best = Some((sub, pos));
        }
    }
    let (_, pos) = best?;
    let (w, h) = (u(pos + 16)?, u(pos + 20)?);
    if w == 0 || h == 0 || w > 512 || h > 512 {
        return None;
    }
    let data = b.get(pos + 36..pos + 36 + (w * h * 4) as usize)?;
    let mut px = Vec::with_capacity(data.len());
    for c in data.chunks_exact(4) {
        // little-endian ARGB words = B G R A bytes
        px.extend_from_slice(&[c[2], c[1], c[0], c[3]]);
    }
    Some((w, h, px))
}

// ---- sound themes -------------------------------------------------------------------------------

fn sound_cards() -> Vec<Card> {
    let mut roots = vec![(data_home().join("sounds"), false)];
    roots.extend(sys_data_dirs().into_iter().map(|d| (d.join("sounds"), true)));
    let mut v: Vec<Card> = themes_in(&roots, &|p| p.join("index.theme").is_file())
        .into_iter()
        .map(|(id, p, builtin)| {
            let (name, desc) = theme_label(&p, &id);
            Card { sample: sound_sample(&p), name, desc, removable: !builtin, id, ..Default::default() }
        })
        .collect();
    sort_cards(&mut v);
    v
}

pub fn sound_sample(theme: &Path) -> Option<PathBuf> {
    let st = theme.join("stereo");
    for n in ["message-new-instant", "message", "bell", "dialog-information", "complete", "outcome-success"] {
        for ext in ["oga", "ogg", "wav", "flac"] {
            let p = st.join(format!("{n}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&st).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort();
    files.into_iter().next()
}

// ---- colour schemes -----------------------------------------------------------------------------

fn scheme_rgb(t: &str, sec: &str, key: &str) -> Option<String> {
    let v = ini_get(t, sec, key)?;
    let n: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (n.len() >= 3).then(|| format!("#{:02x}{:02x}{:02x}", n[0], n[1], n[2]))
}

fn scheme_cards(lang: &str) -> Vec<Card> {
    let t = crate::i18n::catalog(lang);
    let mut v = vec![Card {
        id: "kvarts".into(),
        name: "Kvarts".into(),
        desc: t.tr("The current Kvarts theme's colours; follows theme changes"),
        ..Default::default()
    }];
    let mut roots = vec![(user_dir("colorschemes"), false)];
    roots.extend(sys_data_dirs().into_iter().map(|d| (d.join("color-schemes"), true)));
    let mut rest: Vec<Card> = vec![];
    for (root, builtin) in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".colors")).map(str::to_owned) else { continue };
            if id == "Kvarts" || rest.iter().any(|c| c.id == id) {
                continue;
            }
            let t = std::fs::read_to_string(&p).unwrap_or_default();
            let sw = [("Colors:Window", "BackgroundNormal"), ("Colors:View", "BackgroundNormal"), ("Colors:Button", "BackgroundNormal"), ("Colors:Window", "ForegroundNormal"), ("Colors:Selection", "BackgroundNormal"), ("Colors:View", "ForegroundNegative")]
                .iter()
                .filter_map(|(s, k)| scheme_rgb(&t, s, k))
                .collect();
            let name = ini_get(&t, "General", &format!("Name[{lang}]")).or_else(|| ini_get(&t, "General", "Name")).unwrap_or_else(|| id.clone());
            rest.push(Card { id, name, swatches: sw, removable: !builtin, ..Default::default() });
        }
    }
    sort_cards(&mut rest);
    v.extend(rest);
    v
}

// ---- install / remove ---------------------------------------------------------------------------

/// is `p` the root of a package of `kind`?
// ---- wallpapers ------------------------------------------------------------------------------
// id = the image's absolute path ("" = no wallpaper). Built-ins: <builtin>/wallpapers; the user's:
// ~/.local/share/wallpapers (also where KDE puts them); system: /usr/share/wallpapers. Plain image files
// and KDE wallpaper packages (folder/contents/images/WxH.ext + metadata.json) are both understood.
const IMG_EXT: [&str; 7] = ["jpg", "jpeg", "png", "webp", "jxl", "avif", "bmp"];

pub(crate) fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| IMG_EXT.contains(&e.to_lowercase().as_str()))
}

/// the biggest picture of a KDE wallpaper package
fn kde_wallpaper(dir: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir.join("contents/images")).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| is_image(p))
        .max_by_key(|p| {
            let s = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            s.split_once('x').and_then(|(w, h)| Some(w.parse::<u64>().ok()? * h.parse::<u64>().ok()?)).unwrap_or(0)
        })
}

/// (path, name) of every wallpaper in a folder
fn wallpapers_in(root: &Path, depth: usize, out: &mut Vec<(PathBuf, String)>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    es.sort();
    for p in es {
        if p.is_dir() {
            if let Some(img) = kde_wallpaper(&p) {
                let meta = std::fs::read_to_string(p.join("metadata.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
                let name = meta
                    .as_ref()
                    .and_then(|m| m["KPlugin"]["Name"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| p.file_name().unwrap_or_default().to_string_lossy().to_string());
                out.push((img, name));
            } else if depth > 0 {
                wallpapers_in(&p, depth - 1, out);
            }
        } else if is_image(&p) {
            out.push((p.clone(), p.file_stem().unwrap_or_default().to_string_lossy().to_string()));
        }
    }
}

/// a small JPEG of the picture in ~/.cache/kvarts/thumbs (made once; a changed file gets a new one)
pub fn thumbnail(p: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let md = std::fs::metadata(p).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (p, md.len(), md.modified().ok()).hash(&mut h);
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("kvarts/thumbs");
    let out = cache.join(format!("{:016x}.jpg", h.finish()));
    if out.is_file() {
        return Some(out);
    }
    let img = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let t = img.thumbnail(480, 270).to_rgb8();
    std::fs::create_dir_all(&cache).ok()?;
    let tmp = out.with_extension("part");
    t.save_with_format(&tmp, image::ImageFormat::Jpeg).ok()?;
    std::fs::rename(&tmp, &out).ok()?;
    Some(out)
}

fn wallpaper_cards(lang: &str) -> Vec<Card> {
    let t = crate::i18n::catalog(lang);
    let mut found: Vec<(PathBuf, String, bool)> = vec![];
    let add = |root: PathBuf, removable: bool, found: &mut Vec<(PathBuf, String, bool)>| {
        let mut v = vec![];
        wallpapers_in(&root, 2, &mut v);
        found.extend(v.into_iter().map(|(p, n)| (p, n, removable)));
    };
    add(data_home().join("kvarts/builtin/wallpapers"), false, &mut found);
    add(user_dir("wallpapers"), true, &mut found);
    for d in sys_data_dirs() {
        add(d.join("kvarts/wallpapers"), false, &mut found);
        add(d.join("wallpapers"), false, &mut found);
    }
    let mut seen = std::collections::HashSet::new();
    found.retain(|(p, _, _)| seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone())));
    // thumbnails in parallel: the first visit decodes big pictures
    let thumbs: Vec<Option<PathBuf>> = std::thread::scope(|s| {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let chunk = found.len().div_ceil(n).max(1);
        let hs: Vec<_> = found.chunks(chunk).map(|c| s.spawn(move || c.iter().map(|(p, _, _)| thumbnail(p)).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut v = vec![Card {
        id: String::new(),
        name: t.tr("No wallpaper"),
        desc: t.tr("The theme's plain background"),
        ..Default::default()
    }];
    v.extend(found.into_iter().zip(thumbs).map(|((p, name, removable), t)| Card {
        id: p.display().to_string(),
        name,
        pics: t.map(Pic::File).into_iter().collect(),
        removable,
        ..Default::default()
    }));
    v
}

fn is_root(kind: &str, p: &Path) -> bool {
    match kind {
        "icons" => p.join("index.theme").is_file() && !p.join("cursors").is_dir(),
        "cursors" => p.join("cursors").is_dir(),
        "sounds" => p.join("index.theme").is_file() && p.join("stereo").is_dir(),
        "kwin-effects" => p.join("metadata.json").is_file() && p.join("contents").is_dir(),
        "gtk" => p.join("gtk-3.0").is_dir() || p.join("gtk-4.0").is_dir(),
        "kvantum" => std::fs::read_dir(p).map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x == "kvconfig"))).unwrap_or(false),
        "decorations" => manifest::is_package(p) || p.join("decoration.svg").exists() || p.join("decoration.svgz").exists(),
        "rices" => crate::rice::is_rice(p),
        k if SHELL_KINDS.contains(&k) => manifest::is_package(p),
        _ => false,
    }
}

fn walk_roots(kind: &str, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if is_root(kind, dir) {
        out.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    es.sort();
    for p in es {
        walk_roots(kind, &p, depth - 1, out);
    }
}

fn files_with(dir: &Path, ext: &str, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth > 0 {
            files_with(&p, ext, depth - 1, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// an error the person reads in Settings, in their language
fn say(text: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    crate::i18n::fill(&crate::i18n::tr(text), args)
}

fn run(cmd: &str, args: &[&std::ffi::OsStr]) -> Result<()> {
    let o = std::process::Command::new(cmd).args(args).output().with_context(|| say(tr_noop("{name} not found"), &[("name", &cmd)]))?;
    if !o.status.success() {
        bail!("{cmd}: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("failed"));
    }
    Ok(())
}

const MAX_ENTRIES: usize = 5000;
const MAX_BYTES: u64 = 200 * 1024 * 1024;
const MAX_DEPTH: usize = 32;

/// a fresh private (0700) folder, created atomically under the runtime or cache folder, never at a guessable /tmp name
pub(crate) fn secure_tmp() -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    let base = std::env::temp_dir().join(format!("kvarts-install-test-{}", std::process::id()));
    #[cfg(not(test))]
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".cache")))
        .join("kvarts-install");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&base)?;
    for _ in 0..16 {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let d = base.join(format!("kvarts-install-{}-{}-{nanos}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        match std::fs::DirBuilder::new().mode(0o700).create(&d) {
            Ok(()) => return Ok(d),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    bail!("cannot create a private temporary folder")
}

/// refuse an archive with too many entries or too much data before anything is written
fn check_archive(archive: &Path) -> Result<()> {
    let o = std::process::Command::new("bsdtar").arg("-tvvf").arg(archive).output().with_context(|| say(tr_noop("{name} not found"), &[("name", &"bsdtar")]))?;
    if !o.status.success() {
        bail!("bsdtar: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("failed"));
    }
    let (mut n, mut total) = (0usize, 0u64);
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        // a text that names files of this computer (`contents=/home/…`): unpacking it would copy them into the package
        if line.starts_with("Archive Format: mtree") {
            bail!(say(tr_noop("cannot unpack (is it an archive?)"), &[]));
        }
        n += 1;
        // `-rw-r--r--  0 user group  SIZE date name`
        total = total.saturating_add(line.split_whitespace().nth(4).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0));
        if n > MAX_ENTRIES || total > MAX_BYTES {
            bail!("the archive is too big (over {MAX_ENTRIES} files or {} MB)", MAX_BYTES >> 20);
        }
    }
    Ok(())
}

/// after unpacking: delete every symlink and special file, count what is left
pub(crate) fn sanitize(dir: &Path, depth: usize, n: &mut usize, total: &mut u64) -> Result<()> {
    if depth > MAX_DEPTH {
        bail!("the archive is nested too deeply");
    }
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        let m = std::fs::symlink_metadata(&p)?;
        *n += 1;
        if m.is_dir() {
            sanitize(&p, depth + 1, n, total)?;
        } else if m.is_file() {
            *total = total.saturating_add(m.len());
        } else {
            let _ = std::fs::remove_file(&p);
        }
        if *n > MAX_ENTRIES || *total > MAX_BYTES {
            bail!("the archive is too big (over {MAX_ENTRIES} files or {} MB)", MAX_BYTES >> 20);
        }
    }
    Ok(())
}

pub(crate) fn copy_tree_plain(src: &Path, dest: &Path, depth: usize) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if depth > MAX_DEPTH {
        bail!("folder nested too deeply");
    }
    std::fs::create_dir(dest)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let from = e.path();
        let to = dest.join(e.file_name());
        let m = std::fs::symlink_metadata(&from)?;
        if m.is_dir() {
            copy_tree_plain(&from, &to, depth + 1)?;
        } else if m.is_file() {
            std::fs::copy(&from, &to)?;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(if m.permissions().mode() & 0o111 != 0 { 0o755 } else { 0o644 }))?;
        } // symlinks and special files are skipped
    }
    Ok(())
}

pub(crate) fn remove_path(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// copy regular files only (symlinks are skipped, never followed) and swap the result in place by rename
pub(crate) fn copy_dir(src: &Path, dest: &Path) -> Result<()> {
    copy_dir_keeping(src, dest, false)
}

/// the same; `keep` leaves what was replaced next to it as `<name>.old`
pub(crate) fn copy_dir_keeping(src: &Path, dest: &Path, keep: bool) -> Result<()> {
    let parent = dest.parent().context("bad destination")?;
    std::fs::create_dir_all(parent)?;
    let name = dest.file_name().context("bad destination")?.to_string_lossy().to_string();
    let (new, old) = (parent.join(format!("{name}.new")), parent.join(format!("{name}.old")));
    remove_path(&new)?;
    if let Err(e) = copy_tree_plain(src, &new, 0) {
        let _ = remove_path(&new);
        return Err(e);
    }
    remove_path(&old)?;
    let had = std::fs::symlink_metadata(dest).is_ok();
    if had {
        std::fs::rename(dest, &old)?;
    }
    if let Err(e) = std::fs::rename(&new, dest) {
        if had {
            let _ = std::fs::rename(&old, dest);
        }
        let _ = remove_path(&new);
        return Err(e.into());
    }
    if !keep {
        let _ = remove_path(&old);
    }
    Ok(())
}

/// `<base>/<id>` for an id that is one safe folder name
fn dest_in(base: &Path, id: &str) -> Result<PathBuf> {
    if !Manifest::valid_id(id) {
        bail!(say(tr_noop("bad package id \"{id}\""), &[("id", &id)]));
    }
    let d = base.join(id);
    if d.parent() != Some(base) {
        bail!(say(tr_noop("bad package id \"{id}\""), &[("id", &id)]));
    }
    Ok(d)
}

/// a package asks for permissions the person has not agreed to yet: nothing was installed
#[derive(Debug)]
pub struct NeedsConsent(pub Vec<(String, Vec<String>)>);
impl std::fmt::Display for NeedsConsent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (name, permissions) in &self.0 {
            writeln!(f, "{name}: {}", permissions.join(", "))?;
        }
        Ok(())
    }
}
impl std::error::Error for NeedsConsent {}

/// install from a folder, an archive (.tar.*, .zip, .7z… via bsdtar) or a single file; returns the new ids
pub fn install(kind: &str, from: &Path, accepted: bool) -> Result<Vec<String>> {
    if !from.exists() {
        bail!(say(tr_noop("{path} does not exist"), &[("path", &from.display())]));
    }
    let tmp = secure_tmp()?;
    let res = (|| {
        let src: PathBuf = if from.is_dir() {
            from.to_path_buf()
        } else {
            let name = from.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            let single = [".colors", ".toml"].iter().any(|e| name.ends_with(e)) || (kind == "wallpapers" && is_image(from));
            if single {
                std::fs::copy(from, tmp.join(from.file_name().unwrap()))?;
            } else {
                check_archive(from).with_context(|| say(tr_noop("cannot unpack (is it an archive?)"), &[]))?;
                run(
                    "bsdtar",
                    &["-xf".as_ref(), from.as_os_str(), "-C".as_ref(), tmp.as_os_str(), "--no-same-owner".as_ref(), "--no-same-permissions".as_ref()],
                )
                .with_context(|| say(tr_noop("cannot unpack (is it an archive?)"), &[]))?;
                sanitize(&tmp, 0, &mut 0, &mut 0)?;
            }
            tmp.clone()
        };
        let mut ids = vec![];
        match kind {
            "wallpapers" => {
                let dest = user_dir(kind);
                std::fs::create_dir_all(&dest)?;
                let mut v = vec![];
                wallpapers_in(&src, 3, &mut v);
                for (p, _) in v {
                    // a KDE package: copy the whole folder; a picture: the file
                    let pkg = p.parent().filter(|d| d.ends_with("contents/images")).and_then(|d| d.parent()?.parent());
                    let target = match pkg {
                        Some(dir) => {
                            let t = dest_in(&dest, &dir.file_name().unwrap_or_default().to_string_lossy())?;
                            copy_dir(dir, &t)?;
                            kde_wallpaper(&t).unwrap_or(t)
                        }
                        None => {
                            let t = dest_in(&dest, &p.file_name().unwrap_or_default().to_string_lossy())?;
                            std::fs::copy(&p, &t)?;
                            t
                        }
                    };
                    ids.push(target.display().to_string());
                }
            }
            "colorschemes" | "themes" => {
                let ext = if kind == "themes" { "toml" } else { "colors" };
                let mut files = vec![];
                files_with(&src, ext, 3, &mut files);
                let dest = user_dir(kind);
                std::fs::create_dir_all(&dest)?;
                for f in files {
                    if kind == "themes" && !std::fs::read_to_string(&f).unwrap_or_default().contains("[theme]") {
                        continue;
                    }
                    let n = f.file_name().unwrap();
                    std::fs::copy(&f, dest_in(&dest, &n.to_string_lossy())?)?;
                    ids.push(n.to_string_lossy().trim_end_matches(&format!(".{ext}")).to_string());
                }
            }
            "rices" => {
                let mut found = vec![];
                walk_roots(kind, &src, 4, &mut found);
                let mut asking = vec![];
                for r in &found {
                    crate::rice::incoming(r)?;
                    asking.extend(crate::rice::asks(r));
                }
                if !accepted && !asking.is_empty() {
                    return Err(NeedsConsent(asking.into_iter().map(|a| (a.name, a.permissions)).collect()).into());
                }
                for r in found {
                    ids.push(install_rice(&r)?);
                }
            }
            _ => {
                let mut found = vec![];
                walk_roots(kind, &src, 4, &mut found);
                // parse every manifest once: this is what is checked, asked about and installed
                let shell = SHELL_KINDS.contains(&kind);
                let mut roots: Vec<(PathBuf, Option<Manifest>)> = vec![];
                for r in found {
                    let aurorae = kind == "decorations" && !manifest::is_package(&r);
                    let m = if shell && !aurorae { Some(Manifest::read(&r).unwrap_or_default()) } else { None };
                    // a manifest that does not parse, or cannot run here, is refused before anything is asked
                    if let Some(m) = &m {
                        if let Some(p) = m.problem(kind) {
                            bail!("{}: {p}", m.id);
                        }
                        if kind == "extensions" {
                            if !r.join("Main.qml").is_file() {
                                bail!("{}: has no Main.qml", m.id);
                            }
                            if let Some((f, line, what)) = manifest::forbidden_qml(&r).into_iter().next() {
                                let name = f.file_name().unwrap_or_default().to_string_lossy();
                                bail!("{}: {name}:{line} uses forbidden `{what}`", m.id);
                            }
                        }
                    }
                    roots.push((r, m));
                }
                if !accepted && shell {
                    let asking: Vec<(String, Vec<String>)> = roots
                        .iter()
                        .filter_map(|(_, m)| m.as_ref())
                        .filter(|m| kind == "extensions" || !m.permissions.is_empty())
                        .map(|m| {
                            let mut perms = m.permissions.clone();
                            if m.gpu {
                                perms.push("GPU rendering".into());
                            }
                            let label = m.name.get(&crate::i18n::current().lang);
                            (if label.is_empty() { m.id.clone() } else { label }, perms)
                        })
                        .collect();
                    if !asking.is_empty() {
                        return Err(NeedsConsent(asking).into());
                    }
                }
                for (r, m) in roots {
                    let mut id = r.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if id.starts_with("kvarts-install-") || id.is_empty() {
                        id = from.file_stem().unwrap_or_default().to_string_lossy().split('.').next().unwrap_or("package").to_string();
                    }
                    let aurorae = m.is_none() && kind == "decorations";
                    if let Some(m) = &m {
                        if !m.id_from_folder {
                            id = m.id.clone();
                        }
                    }
                    let dest = dest_in(&if aurorae { user_dir("aurorae") } else { user_dir(kind) }, &id)?;
                    copy_dir(&r, &dest)?;
                    // a repository from a stranger's archive can name programs for git to run
                    let _ = remove_path(&dest.join(".git"));
                    // what landed must still ask for exactly what was agreed to
                    if let Some(m) = &m {
                        let now = Manifest::read(&dest).map(|n| n.permissions).unwrap_or_default();
                        if now != m.permissions {
                            let _ = remove_path(&dest);
                            bail!("{}: the manifest changed while it was being installed", m.id);
                        }
                    }
                    ids.push(if aurorae { format!("aurorae:{id}") } else { id });
                }
            }
        }
        if ids.is_empty() {
            bail!(say(tr_noop("no {kind} package found in {path}"), &[("kind", &kind), ("path", &from.display())]));
        }
        Ok(ids)
    })();
    let _ = remove_path(&tmp);
    res
}

/// put a rice that was checked and agreed to in its place, keeping the version it replaces
fn install_rice(from: &Path) -> Result<String> {
    let rice = crate::rice::incoming(from)?;
    let dest = dest_in(&user_dir("rices"), &rice.id)?;
    let agreed = crate::rice::asks(from);
    copy_dir_keeping(from, &dest, true)?;
    let _ = remove_path(&dest.join(".git"));
    if crate::rice::asks(&dest) != agreed {
        let _ = remove_path(&dest);
        bail!("{}: the rice changed while it was being installed", rice.id);
    }
    Ok(rice.id)
}

/// delete a user-installed package (built-ins are refused)
pub fn remove(kind: &str, id: &str) -> Result<()> {
    if kind == "wallpapers" {
        // id = a path inside the user's wallpaper folder: the picture, or the KDE package holding it
        let base = user_dir(kind).canonicalize().unwrap_or_else(|_| user_dir(kind));
        let p = Path::new(id).canonicalize().with_context(|| say(tr_noop("{name} not found"), &[("name", &id)]))?;
        let Ok(rel) = p.strip_prefix(&base) else { bail!(say(tr_noop("only wallpapers you added can be removed"), &[])) };
        let top = base.join(rel.components().next().context("bad path")?);
        remove_path(&top)?;
        return Ok(());
    }
    if id.is_empty() || id.contains('/') || id.contains("..") {
        bail!("bad id");
    }
    let (base, name) = match (kind, id.strip_prefix("aurorae:")) {
        ("decorations", Some(a)) => (user_dir("aurorae"), a.to_string()),
        ("colorschemes", _) => (user_dir(kind), format!("{id}.colors")),
        ("themes", _) => (user_dir(kind), format!("{id}.toml")),
        ("icons" | "cursors", _) => {
            let p = [data_home().join("icons"), home().join(".icons")].into_iter().map(|d| d.join(id)).find(|p| std::fs::symlink_metadata(p).is_ok());
            match p {
                Some(p) => (p.parent().unwrap().to_path_buf(), id.to_string()),
                None => bail!(say(tr_noop("only themes you installed can be removed"), &[])),
            }
        }
        _ => (user_dir(kind), id.to_string()),
    };
    if kind == "rices" {
        remove_path(&base.join(format!("{name}.old")))?;
    }
    let p = base.join(name);
    match std::fs::symlink_metadata(&p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(&p)?,
        Ok(_) => std::fs::remove_file(&p)?,
        Err(_) => bail!(say(tr_noop("only packages you installed can be removed"), &[])),
    }
    Ok(())
}

/// the packages of `kind` that use the settings of the package `id` (`settings_from`)
pub fn sharing_settings(kind: &str, id: &str) -> Vec<String> {
    list(kind).into_iter().filter(|(i, d, _)| i != id && Manifest::read(d).is_some_and(|m| m.settings_from.as_deref() == Some(id))).map(|(i, _, _)| i).collect()
}

/// `settings.toml` of every Kvarts package: a package may bring its own settings page
pub fn settings_manifests() -> Vec<PathBuf> {
    let mut v = vec![];
    for k in SHELL_KINDS {
        for (_, dir, _) in list(k).into_iter().filter(|(_, d, _)| Manifest::read(d).is_some_and(|m| m.problem(k).is_none())) {
            let p = dir.join("settings.toml");
            if p.is_file() {
                v.push(p);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn copy_dir_skips_symlinks_and_replaces() {
        let d = std::env::temp_dir().join(format!("kvarts-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src/sub")).unwrap();
        std::fs::write(d.join("src/a.txt"), "a").unwrap();
        std::fs::write(d.join("secret"), "s").unwrap();
        std::os::unix::fs::symlink(d.join("secret"), d.join("src/link")).unwrap();
        std::fs::create_dir_all(d.join("out/pkg")).unwrap();
        std::fs::write(d.join("out/pkg/old"), "o").unwrap();
        copy_dir(&d.join("src"), &d.join("out/pkg")).unwrap();
        assert!(d.join("out/pkg/a.txt").is_file());
        assert!(d.join("out/pkg/sub").is_dir());
        assert!(!d.join("out/pkg/link").exists() && !d.join("out/pkg/old").exists());
        assert!(!d.join("out/pkg.new").exists() && !d.join("out/pkg.old").exists());
        assert!(dest_in(&d, "..").is_err() && dest_in(&d, "a/b").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    use super::*;
    #[test]
    fn install_list_remove() {
        let base = std::env::temp_dir().join(format!("kvarts-pkg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        struct RestoreEnv(Vec<(&'static str, Option<std::ffi::OsString>)>);
        impl Drop for RestoreEnv {
            fn drop(&mut self) {
                for (k, v) in &self.0 {
                    // SAFETY: test-only env cleanup matching the set_var calls below
                    unsafe {
                        match v {
                            Some(val) => std::env::set_var(k, val),
                            None => std::env::remove_var(k),
                        }
                    }
                }
            }
        }
        let _restore = RestoreEnv(
            ["XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_DATA_DIRS", "XDG_CACHE_HOME"]
                .into_iter()
                .map(|k| (k, std::env::var_os(k)))
                .collect(),
        );
        // SAFETY: the only test in this crate that touches the environment, restored on drop
        unsafe {
            std::env::set_var("XDG_DATA_HOME", base.join("data"));
            std::env::set_var("XDG_CONFIG_HOME", base.join("config"));
            std::env::set_var("XDG_DATA_DIRS", base.join("none"));
        }
        // an archive holding one panel package inside a top folder
        let src = base.join("src/my-panel-1.0/coolbar");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("meta.toml"), "name = \"Cool bar\"\n").unwrap();
        // a legacy meta.toml package (API 0) is too old to install
        assert!(install("panels", &src, true).unwrap_err().to_string().contains("old Kvarts"));
        std::fs::rename(src.join("meta.toml"), src.join("kvarts.toml")).unwrap();
        std::fs::write(src.join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        let arc = base.join("coolbar.tar.gz");
        assert!(std::process::Command::new("bsdtar").args(["-czf"]).arg(&arc).arg("-C").arg(base.join("src")).arg("my-panel-1.0").status().unwrap().success());
        assert_eq!(install("panels", &arc, true).unwrap(), vec!["coolbar".to_string()]);
        let list = base.join("list.zip");
        std::fs::write(&list, format!("#mtree\nx.toml type=file contents={}\n", src.join("kvarts.toml").display())).unwrap();
        assert!(install("panels", &list, true).is_err());
        let c = cards("panels");
        assert!(c.iter().any(|c| c.id == "coolbar" && c.name == "Cool bar" && c.removable));
        assert!(find("panels", "coolbar").is_some());
        // an icon theme folder
        let it = base.join("src/MyIcons");
        std::fs::create_dir_all(it.join("48x48/places")).unwrap();
        std::fs::write(it.join("index.theme"), "[Icon Theme]\nName=My Icons\nDirectories=48x48/places\n\n[48x48/places]\nSize=48\n").unwrap();
        std::fs::write(it.join("48x48/places/folder.png"), b"x").unwrap();
        assert_eq!(install("icons", &it, true).unwrap(), vec!["MyIcons".to_string()]);
        // wallpapers: a built-in picture, then one the user adds; thumbnails are made, only the user's can go
        unsafe { std::env::set_var("XDG_CACHE_HOME", base.join("cache")); }
        let bw = base.join("data/kvarts/builtin/wallpapers");
        std::fs::create_dir_all(&bw).unwrap();
        image::RgbImage::from_pixel(64, 36, image::Rgb([10, 20, 30])).save(bw.join("Built In.png")).unwrap();
        let pic = base.join("src/sunset.jpg");
        image::RgbImage::from_pixel(800, 450, image::Rgb([200, 90, 40])).save(&pic).unwrap();
        let ids = install("wallpapers", &pic, true).unwrap();
        assert_eq!(ids.len(), 1);
        let wc = cards("wallpapers");
        assert_eq!(wc[0].id, "");
        assert!(wc.iter().any(|c| c.name == "Built In" && !c.removable && c.pics.len() == 1));
        let mine = wc.iter().find(|c| c.name == "sunset").unwrap();
        assert!(mine.removable && mine.pics.len() == 1);
        assert!(remove("wallpapers", &bw.join("Built In.png").display().to_string()).is_err());
        remove("wallpapers", &ids[0]).unwrap();
        assert!(!cards("wallpapers").iter().any(|c| c.name == "sunset"));
        let ic = cards("icons");
        let mine = ic.iter().find(|c| c.id == "MyIcons").unwrap();
        assert_eq!(mine.name, "My Icons");
        assert_eq!(mine.pics.len(), 1);
        // a colour scheme file
        let cs = base.join("src/Nice.colors");
        std::fs::write(&cs, "[General]\nName=Nice\n[Colors:Window]\nBackgroundNormal=10,20,30\n").unwrap();
        assert_eq!(install("colorschemes", &cs, true).unwrap(), vec!["Nice".to_string()]);
        assert!(cards("colorschemes").iter().any(|c| c.id == "Nice" && c.swatches == vec!["#0a141e".to_string()]));
        // manifest v1: the id comes from kvarts.toml, not the folder name
        let v1 = base.join("src/v1/some-folder");
        std::fs::create_dir_all(&v1).unwrap();
        std::fs::write(v1.join("kvarts.toml"), "id = \"slim\"\nversion = \"1.0.0\"\napi = 1\nslot = \"panel\"\nname = \"Slim\"\n").unwrap();
        assert_eq!(install("panels", &v1, true).unwrap(), vec!["slim".to_string()]);
        assert!(find("panels", "slim").is_some());
        // packages that cannot run are refused: newer API, wrong slot
        std::fs::write(v1.join("kvarts.toml"), "id = \"future\"\napi = 99\nslot = \"panel\"\n").unwrap();
        assert!(install("panels", &v1, true).unwrap_err().to_string().contains("newer Kvarts"));
        std::fs::write(v1.join("kvarts.toml"), "id = \"lnch\"\nslot = \"launcher\"\n").unwrap();
        assert!(install("panels", &v1, true).is_err());
        assert!(install("launchers", &v1, true).is_ok());
        // a user package that stops running (edited to a newer API) falls back to the built-in of the same id
        let bi = base.join("data/kvarts/builtin/panels/slim");
        std::fs::create_dir_all(&bi).unwrap();
        std::fs::write(bi.join("kvarts.toml"), "name = \"Built-in slim\"\n").unwrap();
        let user = find("panels", "slim").unwrap();
        assert!(!user.starts_with(base.join("data/kvarts/builtin")));
        std::fs::write(user.join("kvarts.toml"), "api = 99\n").unwrap();
        assert_eq!(find("panels", "slim").unwrap(), bi);
        let card = cards("panels").into_iter().find(|c| c.id == "slim").unwrap();
        assert!(card.problem.is_some() && card.removable && card.desc.starts_with('⚠'));
        remove("panels", "slim").unwrap();
        remove("launchers", "lnch").unwrap();
        remove("panels", "coolbar").unwrap();
        remove("icons", "MyIcons").unwrap();
        remove("colorschemes", "Nice").unwrap();
        assert!(find("panels", "coolbar").is_none());
        assert!(remove("panels", "../x").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_package_asking_for_permissions_waits_for_consent() {
        let d = std::env::temp_dir().join(format!("kvarts-consent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("asker")).unwrap();
        std::fs::write(d.join("asker/kvarts.toml"), "id = \"asker\"\napi = 1\nslot = \"panel\"\nname = \"Asker\"\npermissions = [\"exec\"]\n").unwrap();
        std::fs::write(d.join("asker/Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        let e = install("panels", &d.join("asker"), false).unwrap_err();
        assert_eq!(e.downcast_ref::<NeedsConsent>().unwrap().0, vec![("Asker".to_string(), vec!["exec".to_string()])]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
