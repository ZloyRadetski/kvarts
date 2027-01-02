//! Shared icon-theme lookup and `.desktop` entry matching for Kvarts (`kvarts-wmd`, `kvarts-ctl icon`).
//!
//! Order of icon lookup: current icon theme (and everything it inherits) -> `hicolor` -> Flatpak exports ->
//! user/system `pixmaps` -> `-symbolic` fallback only when no full-colour icon exists.
//! Matching is exact-first, then case-insensitive so mixed-case IDs (e.g. `org.prismlauncher.PrismLauncher`)
//! resolve even when normalized to lowercase.
use crate::fswatch::Paths;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};

pub const EXT: [&str; 6] = ["svg", "svgz", "png", "webp", "ico", "xpm"];

const STRIP_SUFFIXES: [&str; 9] = [
    ".desktop",
    "-app",
    "-bin",
    "-desktop",
    "-wayland",
    "-electron",
    "-x86_64",
    "-gtk",
    "-qt",
];

const WRAPPER_BINS: [&str; 13] = [
    "env",
    "gamemoderun",
    "mangohud",
    "prime-run",
    "optirun",
    "primusrun",
    "firejail",
    "bwrap",
    "nohup",
    "nice",
    "ionice",
    "dbus-launch",
    "setsid",
];

const GENERIC_RUNTIMES: [&str; 28] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "flatpak",
    "python",
    "python2",
    "python3",
    "java",
    "javaw",
    "node",
    "nodejs",
    "electron",
    "wine",
    "wine64",
    "wine-preloader",
    "wine64-preloader",
    "wineserver",
    "xdg-open",
    "steam",
    "glfw",
    "sdl_app",
    "wish",
    "perl",
    "ruby",
    "lua",
    "dotnet",
];

/// Generic interpreter/runtime names that must not match unrelated `.desktop` entries or generic runtime icons
/// (so e.g. a Java/GLFW game like Minecraft uses its window's own icon instead of a generic runtime icon).
pub fn is_generic_runtime(name: &str) -> bool {
    let s = name.trim().to_ascii_lowercase();
    if s.is_empty() {
        return false;
    }
    if GENERIC_RUNTIMES.contains(&s.as_str()) {
        return true;
    }
    if let Some(rest) = s.strip_prefix("python")
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit() || c == '.')
    {
        return true;
    }
    if let Some(rest) = s.strip_prefix("electron")
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}

/// Where icon themes live, most specific first.
pub fn base_dirs() -> Vec<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let mut v = vec![data_home.join("icons"), home().join(".icons")];
    for d in data_dirs.split(':').filter(|d| !d.is_empty()) {
        push_unique_dir(&mut v, Path::new(d).join("icons"));
    }
    push_unique_dir(&mut v, home().join(".local/share/flatpak/exports/share/icons"));
    push_unique_dir(&mut v, PathBuf::from("/var/lib/flatpak/exports/share/icons"));
    v
}

/// Pixmap directories, searched *after* icon themes so themes always win over legacy pixmaps.
pub fn pixmap_dirs() -> Vec<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let mut v = vec![data_home.join("pixmaps")];
    push_unique_dir(&mut v, PathBuf::from("/usr/local/share/pixmaps"));
    push_unique_dir(&mut v, PathBuf::from("/usr/share/pixmaps"));
    v
}

/// Application `.desktop` directories, most specific first.
pub fn desktop_dirs() -> Vec<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let mut v = vec![data_home.join("applications")];
    for d in data_dirs.split(':').filter(|d| !d.is_empty()) {
        push_unique_dir(&mut v, Path::new(d).join("applications"));
    }
    push_unique_dir(&mut v, home().join(".local/share/flatpak/exports/share/applications"));
    push_unique_dir(&mut v, PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    v
}

fn push_unique_dir(list: &mut Vec<PathBuf>, p: PathBuf) {
    if !list.iter().any(|x| x == &p) {
        list.push(p);
    }
}

pub fn ini(path: &Path, section: &str, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut inside = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == format!("[{section}]");
        } else if inside
            && let Some((k, v)) = l.split_once('=')
            && k.trim() == key
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// The icon theme in use (from qt6ct or kdeglobals), followed by its `Inherits` chain, ending in `hicolor`.
pub fn theme_chain() -> Vec<String> {
    let cfg = config_home();
    let first = ini(&cfg.join("qt6ct/qt6ct.conf"), "Appearance", "icon_theme")
        .or_else(|| ini(&cfg.join("kdeglobals"), "Icons", "Theme"));
    let dirs = base_dirs();
    let mut chain: Vec<String> = vec![];
    let mut todo: Vec<String> = first.into_iter().collect();
    while !todo.is_empty() {
        let t = todo.remove(0);
        if chain.contains(&t) {
            continue;
        }
        let inherits = dirs.iter().find_map(|d| ini(&d.join(&t).join("index.theme"), "Icon Theme", "Inherits"));
        chain.push(t);
        todo.extend(
            inherits
                .iter()
                .flat_map(|s| s.split(','))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        );
    }
    if !chain.iter().any(|t| t == "hicolor") {
        chain.push("hicolor".into());
    }
    chain
}

/// The size a theme subdirectory represents: `"scalable"` (best), `"48x48"`/`"48"` -> 48,
/// `"48x48@2"`/`"48@2x"` -> 96; `"symbolic"`/`"stock"` -> None.
pub fn weight(dir: &str) -> Option<u32> {
    if dir == "scalable" {
        return Some(100_000);
    }
    let digits_end = dir.bytes().take_while(u8::is_ascii_digit).count();
    if digits_end == 0 {
        return None;
    }
    let base: u32 = dir[..digits_end].parse().ok()?;
    let rest = &dir[digits_end..];
    let after_x = if let Some(r) = rest.strip_prefix('x') {
        let n = r.bytes().take_while(u8::is_ascii_digit).count();
        &r[n..]
    } else {
        rest
    };
    let scale = if let Some(r) = after_x.strip_prefix('@') {
        let n = r.bytes().take_while(u8::is_ascii_digit).count();
        r[..n].parse::<u32>().ok().filter(|&s| s > 0).unwrap_or(1)
    } else {
        1
    };
    base.checked_mul(scale)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct IconRank {
    is_apps: bool,
    weight: u32,
}

fn is_symbolic_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("symbolic") || name.to_ascii_lowercase().ends_with("-symbolic")
}

fn is_apps_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("apps") || name.eq_ignore_ascii_case("applications")
}

fn walk_theme_find(
    dir: &Path,
    depth: u32,
    cur_weight: Option<u32>,
    is_symbolic: bool,
    is_apps: bool,
    bare: &str,
    best: &mut Option<(IconRank, PathBuf)>,
    best_ci: &mut Option<(IconRank, PathBuf)>,
    symbolic_fallback: &mut Option<(IconRank, PathBuf)>,
) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "cursors" || name == "cursors_scalable" {
            continue;
        }
        let sym = is_symbolic || is_symbolic_dir(&name);
        let apps = is_apps || is_apps_dir(&name);
        let w = weight(&name).or(cur_weight);

        if sym {
            let rank = IconRank { is_apps: apps, weight: w.unwrap_or(0) };
            if symbolic_fallback.as_ref().is_none_or(|(br, _)| rank > *br) {
                let exact = [format!("{bare}-symbolic.svg"), format!("{bare}.svg")]
                    .into_iter()
                    .map(|f| path.join(f))
                    .find(|p| p.is_file());
                if let Some(f) = exact
                    .or_else(|| find_ci_in_dir(&path, &format!("{bare}-symbolic")))
                    .or_else(|| find_ci_in_dir(&path, bare))
                {
                    *symbolic_fallback = Some((rank, f));
                }
            }
        } else if let Some(w) = w {
            let rank = IconRank { is_apps: apps, weight: w };
            let mut hit = false;
            for e in EXT {
                let f = path.join(format!("{bare}.{e}"));
                if f.is_file() {
                    hit = true;
                    if best.as_ref().is_none_or(|(br, _)| rank > *br) {
                        *best = Some((rank, f));
                    }
                    break;
                }
            }
            if !hit
                && best.as_ref().is_none_or(|(br, _)| rank > *br)
                && best_ci.as_ref().is_none_or(|(br, _)| rank > *br)
                && let Some(f) = find_ci_in_dir(&path, bare)
            {
                *best_ci = Some((rank, f));
            }
        }

        if depth < 3 {
            walk_theme_find(&path, depth + 1, w, sym, apps, bare, best, best_ci, symbolic_fallback);
        }
    }
}

fn find_flat_in_dir(dir: &Path, bare: &str) -> Option<PathBuf> {
    for e in EXT {
        let f = dir.join(format!("{bare}.{e}"));
        if f.is_file() {
            return Some(f);
        }
    }
    find_ci_in_dir(dir, bare)
}

/// Resolve an icon name (or absolute path) against `chain`, `dirs`, and `pixmaps`.
/// Exact case matches first; falls back to case-insensitive match within each theme, then top-level icon dirs,
/// then pixmaps, then symbolic.
pub fn find_in(name: &str, chain: &[String], dirs: &[PathBuf], pixmaps: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() || name.contains("..") {
        return None;
    }
    if name.starts_with('/') {
        return Path::new(name).is_file().then(|| PathBuf::from(name));
    }
    let bare = EXT.iter().find_map(|e| name.strip_suffix(&format!(".{e}"))).unwrap_or(name);
    let mut symbolic_fallback: Option<(IconRank, PathBuf)> = None;

    for theme in chain {
        let mut best: Option<(IconRank, PathBuf)> = None;
        let mut best_ci: Option<(IconRank, PathBuf)> = None;
        for base in dirs {
            let root = base.join(theme);
            if !root.is_dir() {
                continue;
            }
            walk_theme_find(&root, 1, None, false, false, bare, &mut best, &mut best_ci, &mut symbolic_fallback);
        }
        if let Some((_, f)) = best.or(best_ci) {
            return Some(f);
        }
    }

    // Root-level icons directly in base_dirs (e.g. /usr/share/icons/cachyos.svg, ~/.local/share/icons/app.png)
    for dir in dirs {
        if let Some(f) = find_flat_in_dir(dir, bare) {
            return Some(f);
        }
    }

    for dir in pixmaps {
        if let Some(f) = find_flat_in_dir(dir, bare) {
            return Some(f);
        }
    }

    symbolic_fallback.map(|(_, p)| p)
}

fn find_ci_in_dir(dir: &Path, bare: &str) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(usize, PathBuf)> = None;
    for entry in rd.flatten() {
        let fname = entry.file_name();
        let Some(s) = fname.to_str() else { continue };
        let Some((stem, ext)) = s.rsplit_once('.') else { continue };
        let Some(ext_rank) = EXT.iter().position(|&e| e.eq_ignore_ascii_case(ext)) else { continue };
        if stem.eq_ignore_ascii_case(bare) {
            let p = entry.path();
            if p.is_file() && best.as_ref().is_none_or(|(r, _)| ext_rank < *r) {
                best = Some((ext_rank, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Resolve an icon name using the active theme chain and standard directories.
pub fn find(name: &str) -> Option<PathBuf> {
    find_in(name, &theme_chain(), &base_dirs(), &pixmap_dirs())
}

fn walk_theme_list(dir: &Path, depth: u32, has_weight: bool, names: &mut BTreeSet<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let dname = entry.file_name().to_string_lossy().into_owned();
            if dname == "cursors" || dname == "cursors_scalable" || is_symbolic_dir(&dname) {
                continue;
            }
            if depth < 3 {
                walk_theme_list(&p, depth + 1, has_weight || weight(&dname).is_some(), names);
            }
        } else if has_weight
            && p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXT.iter().any(|&x| x.eq_ignore_ascii_case(e)))
            && let Some(n) = p.file_stem().and_then(|n| n.to_str()).filter(|n| !n.ends_with("-symbolic") && !n.contains(".."))
        {
            names.insert(n.to_string());
        }
    }
}

/// Every full-colour icon name available in `chain`, `dirs`, and `pixmaps` (for the icon picker).
pub fn list_in(chain: &[String], dirs: &[PathBuf], pixmaps: &[PathBuf]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for theme in chain {
        for base in dirs {
            let root = base.join(theme);
            if root.is_dir() {
                walk_theme_list(&root, 1, false, &mut names);
            }
        }
    }
    let mut add_flat = |dir: &Path| {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = f.path();
            if p.is_file()
                && p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXT.iter().any(|&x| x.eq_ignore_ascii_case(e)))
                && let Some(n) = p.file_stem().and_then(|n| n.to_str()).filter(|n| !n.ends_with("-symbolic") && !n.contains(".."))
            {
                names.insert(n.to_string());
            }
        }
    };
    for d in dirs {
        add_flat(d);
    }
    for p in pixmaps {
        add_flat(p);
    }
    names
}

pub fn list() -> BTreeSet<String> {
    list_in(&theme_chain(), &base_dirs(), &pixmap_dirs())
}

// ---- .desktop entry index and window-to-icon resolver ----------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopInfo {
    pub id: String,
    pub icon: String,
    pub no_display: bool,
}

#[derive(Debug, Default, Clone)]
pub struct DesktopIndex {
    by_id: HashMap<String, DesktopInfo>,
    by_wm_class: HashMap<String, DesktopInfo>,
    by_exec: HashMap<String, DesktopInfo>,
    by_name: HashMap<String, DesktopInfo>,
}

impl DesktopIndex {
    pub fn load() -> Self {
        Self::load_from(&desktop_dirs())
    }

    pub fn load_from(dirs: &[PathBuf]) -> Self {
        let mut idx = DesktopIndex::default();
        for root in dirs {
            let mut stack = vec![(root.clone(), 0u32)];
            while let Some((dir, depth)) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&dir) else { continue };
                let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
                paths.sort();
                for path in paths {
                    if path.is_dir() {
                        if depth < 4 {
                            stack.push((path, depth + 1));
                        }
                        continue;
                    }
                    if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                        continue;
                    }
                    let Some(rel) = path.strip_prefix(root).ok().and_then(|r| r.to_str()) else { continue };
                    let Some(id_raw) = rel.strip_suffix(".desktop") else { continue };
                    let id = id_raw.replace('/', "-");
                    let stem = path.file_stem().and_then(|s| s.to_str()).map(str::to_string);
                    let Ok(text) = std::fs::read_to_string(&path) else { continue };
                    let Some(parsed) = parse_desktop(&text) else { continue };
                    if parsed.icon.is_empty() {
                        continue;
                    }
                    let info = DesktopInfo { id: id.clone(), icon: parsed.icon, no_display: parsed.no_display };
                    insert_prefer_visible(&mut idx.by_id, id.to_ascii_lowercase(), info.clone());
                    if let Some(stem) = stem
                        && !stem.eq_ignore_ascii_case(&id)
                    {
                        insert_prefer_visible(&mut idx.by_id, stem.to_ascii_lowercase(), info.clone());
                    }
                    if !parsed.wm_class.is_empty() {
                        insert_prefer_visible(&mut idx.by_wm_class, parsed.wm_class.to_ascii_lowercase(), info.clone());
                    }
                    if let Some(steam_id) = parsed.steam_app_id {
                        insert_prefer_visible(&mut idx.by_wm_class, format!("steam_app_{steam_id}"), info.clone());
                    }
                    if !parsed.exec_bin.is_empty() && !is_generic_runtime(&parsed.exec_bin) {
                        insert_prefer_visible(&mut idx.by_exec, parsed.exec_bin.to_ascii_lowercase(), info.clone());
                        for c in normalized_variants(&parsed.exec_bin) {
                            if !is_generic_runtime(&c) {
                                insert_prefer_visible(&mut idx.by_exec, c.to_ascii_lowercase(), info.clone());
                            }
                        }
                    }
                    if !parsed.name.is_empty() {
                        insert_prefer_visible(&mut idx.by_name, parsed.name.to_ascii_lowercase(), info);
                    }
                }
            }
        }
        idx
    }

    /// Look up a desktop entry by any identifier (`app`, `wm_class`, `wm_name`, or exe basename).
    pub fn lookup(&self, raw: &str) -> Option<&DesktopInfo> {
        for cand in normalized_variants(raw) {
            let k = cand.to_ascii_lowercase();
            if let Some(d) = self.by_id.get(&k).or_else(|| self.by_wm_class.get(&k)).or_else(|| self.by_exec.get(&k)).or_else(|| self.by_name.get(&k)) {
                return Some(d);
            }
        }
        None
    }
}

fn insert_prefer_visible(map: &mut HashMap<String, DesktopInfo>, key: String, info: DesktopInfo) {
    match map.get(&key) {
        None => {
            map.insert(key, info);
        }
        Some(existing) if existing.no_display && !info.no_display => {
            map.insert(key, info);
        }
        _ => {}
    }
}

struct ParsedDesktop {
    icon: String,
    wm_class: String,
    name: String,
    exec_bin: String,
    steam_app_id: Option<String>,
    no_display: bool,
}

fn parse_desktop(text: &str) -> Option<ParsedDesktop> {
    let mut in_main = false;
    let mut icon = String::new();
    let mut wm_class = String::new();
    let mut name = String::new();
    let mut exec_bin = String::new();
    let mut steam_app_id = None;
    let mut no_display = false;
    let mut hidden = false;

    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') {
            in_main = l == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "Icon" => icon = v.to_string(),
            "StartupWMClass" => wm_class = v.to_string(),
            "Name" => name = v.to_string(),
            "Exec" => {
                exec_bin = extract_exec_bin(v);
                steam_app_id = extract_steam_rungameid(v);
            }
            "NoDisplay" => no_display = v.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    if hidden {
        return None;
    }
    Some(ParsedDesktop { icon, wm_class, name, exec_bin, steam_app_id, no_display })
}

fn extract_steam_rungameid(exec: &str) -> Option<String> {
    let idx = exec.find("steam://rungameid/")?;
    let rest = &exec[idx + "steam://rungameid/".len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

/// Extract the executable basename from a `.desktop` `Exec=` line, skipping wrappers (`env`, `gamemoderun`,
/// `mangohud`, etc.), flags, and `KEY=VAL` prefixes, and unwrapping `flatpak run <app-id>`.
fn extract_exec_bin(exec: &str) -> String {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in exec.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }

    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        let base = Path::new(tok).file_name().and_then(|n| n.to_str()).unwrap_or(tok);
        let lower = base.to_ascii_lowercase();
        if tok == "--" {
            i += 1;
            continue;
        }
        if tok.contains('=') && !tok.starts_with('/') {
            i += 1;
            continue;
        }
        if WRAPPER_BINS.contains(&lower.as_str()) {
            i += 1;
            while i < tokens.len() {
                let next = &tokens[i];
                if next == "-u" || next == "--unset" || next == "-C" || next == "--chdir" {
                    i += 2;
                } else if next.starts_with('-') {
                    i += 1;
                } else {
                    break;
                }
            }
            continue;
        }
        if lower == "flatpak" {
            // `flatpak run [options...] <app-id>`
            if let Some(run_pos) = tokens[i + 1..].iter().position(|t| t == "run") {
                for cand in &tokens[i + 1 + run_pos + 1..] {
                    if !cand.starts_with('-') && !cand.starts_with('%') {
                        return cand.clone();
                    }
                }
            }
            return String::new();
        }
        if tok.starts_with('-') || tok.starts_with('%') {
            i += 1;
            continue;
        }
        let stripped = base
            .strip_suffix(".AppImage")
            .or_else(|| base.strip_suffix(".appimage"))
            .unwrap_or(base);
        return stripped.to_string();
    }
    String::new()
}

/// Produce ordered lookup variants: original (sans `.desktop`), suffix-stripped (e.g. `antigravity-app` -> `antigravity`),
/// and reverse-DNS tail (`org.kde.spectacle` -> `spectacle`).
pub fn normalized_variants(raw: &str) -> Vec<String> {
    let s = raw.trim().strip_suffix(".desktop").unwrap_or(raw.trim());
    if s.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    let mut push = |v: &str| {
        let v = v.trim();
        if !v.is_empty() && !out.iter().any(|x: &String| x == v) {
            out.push(v.to_string());
        }
    };
    push(s);

    // Strip common packaging/runtime suffixes (case-insensitive)
    let lower = s.to_ascii_lowercase();
    for suf in STRIP_SUFFIXES {
        if lower.ends_with(suf) && s.len() > suf.len() {
            push(&s[..s.len() - suf.len()]);
        }
    }

    // Reverse-DNS tail (e.g. org.kde.spectacle -> spectacle, org.prismlauncher.PrismLauncher -> PrismLauncher)
    if let Some((_, tail)) = s.rsplit_once('.') {
        push(tail);
        let tlow = tail.to_ascii_lowercase();
        for suf in STRIP_SUFFIXES {
            if tlow.ends_with(suf) && tail.len() > suf.len() {
                push(&tail[..tail.len() - suf.len()]);
            }
        }
    }
    out
}

/// Resolve a window's icon path using all available hints (`app`, `wm_class`, `wm_name`, and optional `exe_path`).
pub fn resolve_window_icon(
    desktops: &DesktopIndex,
    chain: &[String],
    icon_dirs: &[PathBuf],
    pixmaps: &[PathBuf],
    hints: &[&str],
    exe_path: Option<&Path>,
) -> Option<PathBuf> {
    // 1. Match a .desktop entry from window identifiers
    for &h in hints {
        if is_generic_runtime(h) {
            continue;
        }
        if let Some(d) = desktops.lookup(h)
            && let Some(p) = find_in(&d.icon, chain, icon_dirs, pixmaps)
        {
            return Some(p);
        }
    }

    // 2. Match a .desktop entry from /proc/<pid>/exe basename or /opt/<Dir>/...
    let mut exe_hints: Vec<String> = Vec::new();
    if let Some(exe) = exe_path {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str())
            && !is_generic_runtime(name)
        {
            exe_hints.push(name.to_string());
        }
        if let Some(parent) = exe.parent()
            && let Some(dir_name) = parent.file_name().and_then(|n| n.to_str())
            && !matches!(dir_name, "bin" | "sbin" | "lib" | "lib64" | "libexec" | "usr" | "local")
            && !is_generic_runtime(dir_name)
        {
            exe_hints.push(dir_name.to_string());
        }
        for h in &exe_hints {
            if let Some(d) = desktops.lookup(h)
                && let Some(p) = find_in(&d.icon, chain, icon_dirs, pixmaps)
            {
                return Some(p);
            }
        }
    }

    // 3. Direct icon-theme lookup on normalized window & exe hints (plus Steam's `steam_app_<id>` -> `steam_icon_<id>`)
    for &h in hints {
        if let Some(rest) = h.trim().to_ascii_lowercase().strip_prefix("steam_app_")
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
            && let Some(p) = find_in(&format!("steam_icon_{rest}"), chain, icon_dirs, pixmaps)
        {
            return Some(p);
        }
        for cand in normalized_variants(h) {
            if is_generic_runtime(&cand) {
                continue;
            }
            if let Some(p) = find_in(&cand, chain, icon_dirs, pixmaps) {
                return Some(p);
            }
        }
    }
    for h in &exe_hints {
        for cand in normalized_variants(h) {
            if is_generic_runtime(&cand) {
                continue;
            }
            if let Some(p) = find_in(&cand, chain, icon_dirs, pixmaps) {
                return Some(p);
            }
        }
    }
    None
}

/// The folders of application entries, for `fswatch::watch`.
pub fn watched_entries() -> Paths {
    let mut dirs = desktop_dirs();
    // entries may lie one folder deeper (kde4/, wine/Programs/)
    for d in desktop_dirs() {
        subdirs(&d, 2, &mut dirs);
    }
    Paths { dirs, files: vec![] }
}

/// All that decides which icon an application has: the entries, the folders of the theme in use and of those it
/// inherits, the setting of the theme, and icons that entries name by their path.
pub fn watched() -> Paths {
    let mut p = watched_entries();
    let bases = base_dirs();
    p.dirs.extend(bases.iter().cloned());
    p.dirs.extend(pixmap_dirs());
    for theme in theme_chain() {
        for root in bases.iter().map(|b| b.join(&theme)).filter(|r| r.is_dir()) {
            subdirs(&root, 2, &mut p.dirs);
            p.dirs.push(root);
        }
    }
    let cfg = config_home();
    p.files = vec![cfg.join("qt6ct/qt6ct.conf"), cfg.join("kdeglobals")];
    p.files.extend(DesktopIndex::load().by_id.into_values().map(|d| PathBuf::from(d.icon)).filter(|i| i.is_absolute()));
    p
}

/// links are followed: a theme often links its folders to another's
fn subdirs(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        if depth > 1 {
            subdirs(&p, depth - 1, out);
        }
        out.push(p);
    }
}

/// What changes when the picture at `path` does, also behind a link; "" when it cannot be read.
pub fn stamp(path: &Path) -> String {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).map(|m| format!("{}.{}.{}.{}", m.ino(), m.size(), m.mtime(), m.mtime_nsec())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Tmp {
            let d = std::env::temp_dir().join(format!("kvarts-icons-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn file(&self, rel: &str, data: &str) -> PathBuf {
            let p = self.0.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, data).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_replaced_picture_has_another_stamp_also_behind_a_link() {
        let t = Tmp::new("stamp");
        let real = t.file("a.svg", "one");
        let link = t.0.join("b.svg");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let before = stamp(&link);
        assert!(!before.is_empty() && before == stamp(&real));
        std::fs::rename(t.file("new.svg", "two"), &real).unwrap();
        assert_ne!(stamp(&link), before);
        std::fs::remove_file(&real).unwrap();
        assert_eq!(stamp(&link), "");
    }

    #[test]
    fn case_insensitive_lookup_finds_mixed_case_icon() {
        let t = Tmp::new("ci");
        let svg = t.file("icons/th/128x128/apps/org.prismlauncher.PrismLauncher.svg", "");
        let dirs = vec![t.0.join("icons")];
        assert_eq!(find_in("org.prismlauncher.prismlauncher", &["th".into()], &dirs, &[]), Some(svg));
    }

    #[test]
    fn theme_beats_pixmaps_and_symbolic_is_last_resort() {
        let t = Tmp::new("prio");
        let themed = t.file("icons/th/48x48/apps/spotify-launcher.svg", "");
        let _pix = t.file("pixmaps/spotify-launcher.png", "");
        let sym = t.file("icons/th/symbolic/apps/only-sym-symbolic.svg", "");
        assert_eq!(find_in("spotify-launcher", &["th".into()], &[t.0.join("icons")], &[t.0.join("pixmaps")]), Some(themed));
        assert_eq!(find_in("only-sym", &["th".into()], &[t.0.join("icons")], &[t.0.join("pixmaps")]), Some(sym));
    }

    #[test]
    fn resolves_antigravity_app_via_suffix_and_exe_matching() {
        let t = Tmp::new("antigrav");
        t.file(
            "apps/antigravity.desktop",
            "[Desktop Entry]\nName=Antigravity\nExec=/usr/bin/antigravity %U\nIcon=antigravity\nStartupWMClass=Antigravity\n",
        );
        let svg = t.file("icons/th/128x128/apps/antigravity.svg", "");
        let idx = DesktopIndex::load_from(&[t.0.join("apps")]);
        let found = resolve_window_icon(
            &idx,
            &["th".into()],
            &[t.0.join("icons")],
            &[],
            &["antigravity-app"],
            Some(Path::new("/opt/Antigravity/antigravity-app")),
        );
        assert_eq!(found, Some(svg));
    }

    #[test]
    fn resolves_exec_with_env_prefix_and_reverse_dns() {
        let t = Tmp::new("exec");
        t.file(
            "apps/com.ayugram.desktop.desktop",
            "[Desktop Entry]\nName=AyuGram\nExec=env DESKTOPINTEGRATION=1 AyuGram -- %U\nIcon=com.ayugram.desktop\nStartupWMClass=AyuGram\n",
        );
        let png = t.file("icons/hicolor/512x512/apps/com.ayugram.desktop.png", "");
        let idx = DesktopIndex::load_from(&[t.0.join("apps")]);
        assert_eq!(
            resolve_window_icon(&idx, &["hicolor".into()], &[t.0.join("icons")], &[], &["ayugram"], None),
            Some(png)
        );
    }

    #[test]
    fn normalized_variants_strip_suffixes_and_reverse_dns() {
        assert_eq!(normalized_variants("antigravity-app"), vec!["antigravity-app", "antigravity"]);
        assert_eq!(normalized_variants("org.kde.spectacle"), vec!["org.kde.spectacle", "spectacle"]);
        assert_eq!(normalized_variants("epicgameslauncher-x86_64"), vec!["epicgameslauncher-x86_64", "epicgameslauncher"]);
    }

    #[test]
    fn scans_nested_desktop_dirs_and_steam_rungameid() {
        let t = Tmp::new("nested");
        t.file(
            "apps/wine/Programs/MyGame.desktop",
            "[Desktop Entry]\nName=My Game\nExec=env -u DISPLAY gamemoderun /opt/game/mygame\nIcon=mygame-icon\n",
        );
        t.file(
            "apps/CS2.desktop",
            "[Desktop Entry]\nName=Counter-Strike 2\nExec=steam steam://rungameid/730\nIcon=steam_icon_730\n",
        );
        let game_png = t.file("icons/hicolor/64x64/apps/mygame-icon.png", "");
        let cs_png = t.file("icons/hicolor/64x64/apps/steam_icon_730.png", "");
        let idx = DesktopIndex::load_from(&[t.0.join("apps")]);

        assert_eq!(
            resolve_window_icon(&idx, &["hicolor".into()], &[t.0.join("icons")], &[], &["wine-Programs-MyGame"], None),
            Some(game_png.clone())
        );
        assert_eq!(
            resolve_window_icon(&idx, &["hicolor".into()], &[t.0.join("icons")], &[], &["mygame"], None),
            Some(game_png)
        );
        assert_eq!(
            resolve_window_icon(&idx, &["hicolor".into()], &[t.0.join("icons")], &[], &["steam_app_730"], None),
            Some(cs_png)
        );
    }

    #[test]
    fn top_level_icons_depth3_symbolic_hidpi_and_apps_context() {
        let t = Tmp::new("layout");
        let top = t.file("icons/cachyos.svg", "");
        let sym_d3 = t.file("icons/th/16x16/symbolic/apps/only-d3-symbolic.svg", "");
        let sym_full = t.file("icons/th/16x16/symbolic/apps/also-pix-symbolic.svg", "");
        let pix = t.file("pixmaps/also-pix.png", "");
        let apps_48 = t.file("icons/th/48x48/apps/shared.png", "");
        let _actions_64 = t.file("icons/th/64x64/actions/shared.png", "");
        let _lo = t.file("icons/th/48x48/apps/hi.png", "");
        let hi = t.file("icons/th/48x48@2/apps/hi.png", "");

        let dirs = vec![t.0.join("icons")];
        let pixmaps = vec![t.0.join("pixmaps")];
        assert_eq!(find_in("cachyos", &["th".into()], &dirs, &pixmaps), Some(top));
        assert_eq!(find_in("only-d3", &["th".into()], &dirs, &pixmaps), Some(sym_d3));
        // depth-3 symbolic must NOT beat full-colour pixmap
        assert_eq!(find_in("also-pix", &["th".into()], &dirs, &pixmaps), Some(pix));
        let _ = sym_full;
        // apps context beats actions context; @2 beats 1x
        assert_eq!(find_in("shared", &["th".into()], &dirs, &pixmaps), Some(apps_48));
        assert_eq!(find_in("hi", &["th".into()], &dirs, &pixmaps), Some(hi));
    }

    #[test]
    fn generic_runtimes_do_not_hijack_window_icons() {
        let t = Tmp::new("runtime");
        t.file("icons/th/64x64/apps/java.svg", "");
        t.file(
            "apps/org.example.Tool.desktop",
            "[Desktop Entry]\nName=Tool\nExec=flatpak run --branch=stable org.example.Tool\nIcon=tool-icon\n",
        );
        let tool = t.file("icons/th/64x64/apps/tool-icon.svg", "");
        let idx = DesktopIndex::load_from(&[t.0.join("apps")]);

        // Minecraft running on java must NOT pick generic java.svg
        assert_eq!(
            resolve_window_icon(
                &idx,
                &["th".into()],
                &[t.0.join("icons")],
                &[],
                &["Minecraft* 1.21.4", "Minecraft* 1.21.4", "GLFW"],
                Some(Path::new("/usr/lib/jvm/java-21/bin/java")),
            ),
            None
        );
        // flatpak run unwraps to app id
        assert_eq!(
            resolve_window_icon(&idx, &["th".into()], &[t.0.join("icons")], &[], &["org.example.Tool"], None),
            Some(tool)
        );
    }
}
