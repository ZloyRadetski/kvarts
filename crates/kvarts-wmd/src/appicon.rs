//! Unified window icon resolver for `kvarts-wmd`.
//!
//! Resolves `Window.icon` to an absolute file path using:
//! 1. Wine/Proton `.exe` icon extraction (`exeicon.rs`);
//! 2. Shared `.desktop` index + suffix normalization + `/proc/<pid>/exe` + case-insensitive theme lookup (`kvarts_config::icons`);
//! 3. AppImage `.DirIcon` extraction from `/tmp/.mount_*` (cached under `~/.cache/kvarts/app-icons/`).
//!
//! Results are cached in memory until something changes on disk (`watch`); then open windows are resolved again too.
use crate::{exeicon, Shared};
use kvarts_config::{fswatch, icons::{self, DesktopIndex}};
use kvarts_proto::{Event, Window};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

struct Cache {
    desktops: DesktopIndex,
    chain: Vec<String>,
    icon_dirs: Vec<PathBuf>,
    pixmaps: Vec<PathBuf>,
    resolved: HashMap<String, Option<String>>,
}

impl Cache {
    fn new() -> Self {
        Cache {
            desktops: DesktopIndex::load(),
            chain: icons::theme_chain(),
            icon_dirs: icons::base_dirs(),
            pixmaps: icons::pixmap_dirs(),
            resolved: HashMap::new(),
        }
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn cache_key(w: &Window) -> String {
    format!("{}|{}|{}", w.app.to_ascii_lowercase(), w.wm_class.to_ascii_lowercase(), w.wm_name.to_ascii_lowercase())
}

/// Look again whenever an application's entry, an icon or the theme changes.
pub fn watch(sh: Arc<Shared>) {
    fswatch::watch("kvarts-wmd: icons", icons::watched, move || refresh(&sh));
}

fn refresh(sh: &Arc<Shared>) {
    *CACHE.lock().unwrap() = None;
    let windows = sh.state.lock().unwrap().windows.clone();
    for mut w in windows {
        // the icon out of a Windows program does not depend on what is watched
        if w.app.to_ascii_lowercase().ends_with(".exe") {
            continue;
        }
        let was = std::mem::take(&mut w.icon);
        set(sh, &mut w);
        if w.icon == was {
            continue;
        }
        // only the icon: the rest may have changed while we looked
        let mut st = sh.state.lock().unwrap();
        if let Some(x) = st.windows.iter_mut().find(|x| x.id == w.id) {
            x.icon = w.icon;
            let _ = sh.events.send(Event::Upsert { window: x.clone() });
        }
    }
    let _ = sh.events.send(Event::Icons {});
}

/// Populate `w.icon` with an absolute file path when one can be resolved.
pub fn set(sh: &Arc<Shared>, w: &mut Window) {
    if !w.icon.is_empty() && Path::new(&w.icon).is_file() {
        return;
    }
    if w.app.is_empty() && w.wm_class.is_empty() && w.wm_name.is_empty() {
        return;
    }

    // Windows games under Wine/Proton
    if w.app.to_ascii_lowercase().ends_with(".exe") {
        exeicon::set(sh, w);
        if !w.icon.is_empty() {
            return;
        }
    }

    let key = cache_key(w);
    let mut guard = CACHE.lock().unwrap();
    let cache = guard.get_or_insert_with(Cache::new);

    if let Some(hit) = cache.resolved.get(&key) {
        if let Some(path) = hit {
            w.icon = path.clone();
        }
        return;
    }

    let exe = (w.pid > 0).then(|| std::fs::read_link(format!("/proc/{}/exe", w.pid)).ok()).flatten();
    let mut found = icons::resolve_window_icon(
        &cache.desktops,
        &cache.chain,
        &cache.icon_dirs,
        &cache.pixmaps,
        &[&w.app, &w.wm_class, &w.wm_name],
        exe.as_deref(),
    )
    .and_then(|p| p.into_os_string().into_string().ok());

    if found.is_none() && w.pid > 0 {
        found = extract_appimage_icon(w.pid, &key, exe.as_deref());
    }

    if let Some(ref path) = found {
        w.icon = path.clone();
    }
    cache.resolved.insert(key, found);
}

/// If `pid` runs from an AppImage mount (`/tmp/.mount_*`), copy its `.DirIcon` into `~/.cache/kvarts/app-icons/`.
fn extract_appimage_icon(pid: u32, key: &str, exe: Option<&Path>) -> Option<String> {
    let mount = exe.and_then(appimage_mount_root).or_else(|| {
        let maps = std::fs::read_to_string(format!("/proc/{pid}/maps")).ok()?;
        maps.lines()
            .filter_map(|l| l.find('/').map(|i| Path::new(&l[i..])))
            .find_map(appimage_mount_root)
    })?;

    let dir_icon = mount.join(".DirIcon");
    let src = std::fs::canonicalize(&dir_icon).unwrap_or(dir_icon);
    if !src.is_file() {
        return None;
    }
    let data = std::fs::read(&src).ok()?;
    if data.is_empty() || data.len() > 4 * 1024 * 1024 {
        return None;
    }
    let ext = if data.starts_with(b"\x89PNG") {
        "png"
    } else if data.starts_with(b"<svg") || data.starts_with(b"<?xml") {
        "svg"
    } else {
        src.extension().and_then(|e| e.to_str()).unwrap_or("png")
    };

    let cache_dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))?
        .join("kvarts/app-icons");
    std::fs::create_dir_all(&cache_dir).ok()?;
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' }).take(120).collect();
    let dst = cache_dir.join(format!("{safe}.{ext}"));
    std::fs::write(&dst, &data).ok()?;
    dst.into_os_string().into_string().ok()
}

fn appimage_mount_root(p: &Path) -> Option<PathBuf> {
    let s = p.to_str()?;
    let rest = s.strip_prefix("/tmp/.mount_")?;
    let name = rest.split('/').next()?;
    if name.is_empty() {
        return None;
    }
    Some(PathBuf::from(format!("/tmp/.mount_{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_appimage_mount_root() {
        assert_eq!(
            appimage_mount_root(Path::new("/tmp/.mount_Handy.dBCPam/usr/bin/handy")),
            Some(PathBuf::from("/tmp/.mount_Handy.dBCPam"))
        );
        assert_eq!(appimage_mount_root(Path::new("/usr/bin/firefox")), None);
    }
}
