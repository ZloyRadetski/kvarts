//! Unified window icon resolver for `kvarts-wmd`.
//!
//! Resolves `Window.icon` to an absolute file path using:
//! 1. Wine/Proton `.exe` icon extraction (`exeicon.rs`);
//! 2. Shared `.desktop` index + suffix normalization + `/proc/<pid>/exe` + case-insensitive theme lookup (`kvarts_config::icons`);
//! 3. AppImage `.DirIcon` extraction from `/tmp/.mount_*` (cached under `~/.cache/kvarts/app-icons/`);
//! 4. Compositor window icons from KWin (`org_kde_plasma_window`: `themed_icon_name_changed` and
//!    `icon_changed` / `get_icon` pixel icons from `_NET_WM_ICON`, `WM_HINTS`, `xdg_toplevel_icon_v1`).
//!
//! Static lookup results are cached in memory until something changes on disk (`watch`); compositor
//! icons are stored per window id and cleaned up when the window closes.
use crate::{exeicon, Shared};
use kvarts_config::{fswatch, icons::{self, DesktopIndex}};
use kvarts_proto::{Event, Window};
use std::{
    collections::HashMap,
    os::fd::{AsRawFd, OwnedFd},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

const MAX_ICON_BYTES: usize = 4 * 1024 * 1024;
const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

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

#[derive(Clone, Debug, PartialEq, Eq)]
enum CompositorIcon {
    Themed(String),
    Pixmap(PathBuf),
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
static COMPOSITOR: Mutex<Option<HashMap<String, CompositorIcon>>> = Mutex::new(None);
static SERIAL: AtomicU64 = AtomicU64::new(1);

fn win_icon_dir() -> PathBuf {
    kvarts_ipc::runtime_dir().join("win-icons")
}

fn cache_key(w: &Window, exe: Option<&Path>) -> String {
    let exe_s = exe.and_then(|p| p.to_str()).unwrap_or("");
    format!(
        "{}|{}|{}|{}",
        w.app.to_ascii_lowercase(),
        w.wm_class.to_ascii_lowercase(),
        w.wm_name.to_ascii_lowercase(),
        exe_s,
    )
}

fn is_generic_kwin_icon(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    matches!(n.as_str(), "" | "wayland" | "xorg" | "x11" | "application-x-executable" | "unknown")
}

/// Look again whenever an application's entry, an icon or the theme changes.
pub fn watch(sh: Arc<Shared>) {
    let _ = std::fs::remove_dir_all(win_icon_dir());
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

/// Forget per-window compositor icon state and remove its temporary PNG file.
pub fn remove(id: &str) {
    let removed = COMPOSITOR.lock().unwrap().as_mut().and_then(|m| m.remove(id));
    if let Some(CompositorIcon::Pixmap(path)) = removed {
        let _ = std::fs::remove_file(path);
    }
}

/// Record a themed icon name reported by KWin for `id` (`org_kde_plasma_window::themed_icon_name_changed`).
pub fn set_compositor_themed(sh: &Arc<Shared>, id: &str, name: &str) {
    if is_generic_kwin_icon(name) {
        return;
    }
    let prev = {
        let mut guard = COMPOSITOR.lock().unwrap();
        let map = guard.get_or_insert_with(HashMap::new);
        let next = CompositorIcon::Themed(name.to_string());
        if map.get(id) == Some(&next) {
            return;
        }
        map.insert(id.to_string(), next)
    };
    if let Some(CompositorIcon::Pixmap(old)) = prev {
        let _ = std::fs::remove_file(old);
    }
    reapply_window(sh, id);
}

/// Asynchronously read a `QDataStream << QIcon` payload from KWin's `org_kde_plasma_window::get_icon(fd)`,
/// extract the largest embedded PNG, write it to tmpfs, and update the window.
pub fn read_compositor_icon(sh: Arc<Shared>, rt: &tokio::runtime::Handle, id: String, read_fd: OwnedFd) {
    let flags = unsafe { libc::fcntl(read_fd.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(read_fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return;
    }
    rt.spawn(async move {
        use tokio::io::AsyncReadExt;
        let Ok(mut rx) = tokio::net::unix::pipe::Receiver::from_owned_fd(read_fd) else { return };
        let read_all = async {
            let mut buf = Vec::new();
            let mut tmp = [0u8; 8192];
            loop {
                match rx.read(&mut tmp).await {
                    Ok(0) => return Some(buf),
                    Ok(n) => {
                        if buf.len() + n > MAX_ICON_BYTES {
                            return None;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    Err(_) => return None,
                }
            }
        };
        let Ok(Some(raw)) = tokio::time::timeout(Duration::from_secs(3), read_all).await else { return };
        let Some(png) = extract_largest_png(&raw) else { return };
        let png_owned = png.to_vec();
        let id_clone = id.clone();
        let saved = tokio::task::spawn_blocking(move || save_win_icon(&id_clone, &png_owned)).await.ok().flatten();
        let Some(path) = saved else { return };

        // Do not leak a file for a window that already closed while we were reading.
        if sh.state.lock().unwrap().gone.contains(&id) {
            let _ = std::fs::remove_file(&path);
            return;
        }
        let prev = {
            let mut guard = COMPOSITOR.lock().unwrap();
            let map = guard.get_or_insert_with(HashMap::new);
            map.insert(id.clone(), CompositorIcon::Pixmap(path))
        };
        reapply_window(&sh, &id);
        if let Some(CompositorIcon::Pixmap(old)) = prev {
            // Give QML a moment to finish loading the previous revision before unlinking it.
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let _ = std::fs::remove_file(old);
            });
        }
    });
}

fn save_win_icon(id: &str, png: &[u8]) -> Option<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = win_icon_dir();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(80).collect();
    if safe.is_empty() {
        return None;
    }
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{safe}-{serial}.png"));
    std::fs::write(&path, png).ok()?;
    Some(path)
}

fn reapply_window(sh: &Arc<Shared>, id: &str) {
    let mut w = {
        let st = sh.state.lock().unwrap();
        let Some(cur) = st.windows.iter().find(|x| x.id == id) else { return };
        cur.clone()
    };
    let was = std::mem::take(&mut w.icon);
    set(sh, &mut w);
    if w.icon == was {
        return;
    }
    let mut st = sh.state.lock().unwrap();
    if let Some(x) = st.windows.iter_mut().find(|x| x.id == id) {
        x.icon = w.icon;
        let _ = sh.events.send(Event::Upsert { window: x.clone() });
    }
}

/// Populate `w.icon` with an absolute file path when one can be resolved.
pub fn set(sh: &Arc<Shared>, w: &mut Window) {
    if !w.icon.is_empty() && Path::new(&w.icon).is_file() {
        return;
    }

    // 1. Windows games under Wine/Proton
    if w.app.to_ascii_lowercase().ends_with(".exe") {
        exeicon::set(sh, w);
        if !w.icon.is_empty() {
            return;
        }
    }

    // 2. Static .desktop / icon-theme lookup + AppImage .DirIcon (when identifiers exist)
    if !w.app.is_empty() || !w.wm_class.is_empty() || !w.wm_name.is_empty() {
        let exe = (w.pid > 0).then(|| std::fs::read_link(format!("/proc/{}/exe", w.pid)).ok()).flatten();
        let key = cache_key(w, exe.as_deref());
        let mut guard = CACHE.lock().unwrap();
        let cache = guard.get_or_insert_with(Cache::new);

        if let Some(hit) = cache.resolved.get(&key) {
            if let Some(path) = hit {
                w.icon = path.clone();
                return;
            }
        } else {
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

            if found.is_some() || w.pid > 0 {
                cache.resolved.insert(key, found.clone());
            }
            if let Some(path) = found {
                w.icon = path;
                return;
            }
        }
    }

    // 3. Compositor-provided window icon (KWin org_kde_plasma_window: _NET_WM_ICON, xdg_toplevel_icon_v1, etc.)
    let comp = COMPOSITOR.lock().unwrap().as_ref().and_then(|m| m.get(&w.id).cloned());
    if let Some(comp) = comp {
        match comp {
            CompositorIcon::Pixmap(path) => {
                if path.is_file() {
                    w.icon = path.to_string_lossy().into_owned();
                }
            }
            CompositorIcon::Themed(name) => {
                let mut guard = CACHE.lock().unwrap();
                let cache = guard.get_or_insert_with(Cache::new);
                if let Some(p) = icons::find_in(&name, &cache.chain, &cache.icon_dirs, &cache.pixmaps) {
                    w.icon = p.to_string_lossy().into_owned();
                }
            }
        }
    }
}

/// Extract the largest valid PNG stream embedded in `data` (e.g. Qt `QDataStream << QIcon`,
/// where each `QPixmap` is serialized as a complete PNG from signature through `IEND`).
pub(crate) fn extract_largest_png(data: &[u8]) -> Option<&[u8]> {
    let mut best: Option<(u64, &[u8])> = None;
    let mut i = 0;
    while i + 33 <= data.len() {
        let Some(rel) = data[i..].windows(8).position(|w| w == PNG_SIG) else { break };
        let start = i + rel;
        if let Some((area, end)) = parse_png_span(data, start) {
            if best.as_ref().is_none_or(|(ba, _)| area > *ba) {
                best = Some((area, &data[start..end]));
            }
            i = end;
        } else {
            i = start + 8;
        }
    }
    best.map(|(_, slice)| slice)
}

fn parse_png_span(data: &[u8], start: usize) -> Option<(u64, usize)> {
    let ihdr = data.get(start + 8..start + 33)?;
    let ihdr_len = u32::from_be_bytes(ihdr[0..4].try_into().ok()?);
    if ihdr_len != 13 || &ihdr[4..8] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(ihdr[8..12].try_into().ok()?);
    let h = u32::from_be_bytes(ihdr[12..16].try_into().ok()?);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut pos = start + 33;
    while pos + 12 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().ok()?) as usize;
        let kind = &data[pos + 4..pos + 8];
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return None;
        }
        let next = pos.checked_add(12)?.checked_add(len)?;
        if next > data.len() {
            return None;
        }
        pos = next;
        if kind == b"IEND" && len == 0 {
            return Some((w as u64 * h as u64, pos));
        }
    }
    None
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
    if data.is_empty() || data.len() > MAX_ICON_BYTES {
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

    fn fake_png(w: u32, h: u32, idat: &[u8]) -> Vec<u8> {
        let mut out = PNG_SIG.to_vec();
        // IHDR
        out.extend(13u32.to_be_bytes());
        out.extend(b"IHDR");
        out.extend(w.to_be_bytes());
        out.extend(h.to_be_bytes());
        out.extend([8, 6, 0, 0, 0]);
        out.extend([0u8; 4]); // crc
        // IDAT
        out.extend((idat.len() as u32).to_be_bytes());
        out.extend(b"IDAT");
        out.extend(idat);
        out.extend([0u8; 4]);
        // IEND
        out.extend(0u32.to_be_bytes());
        out.extend(b"IEND");
        out.extend([0u8; 4]);
        out
    }

    #[test]
    fn detects_appimage_mount_root() {
        assert_eq!(
            appimage_mount_root(Path::new("/tmp/.mount_Handy.dBCPam/usr/bin/handy")),
            Some(PathBuf::from("/tmp/.mount_Handy.dBCPam"))
        );
        assert_eq!(appimage_mount_root(Path::new("/usr/bin/firefox")), None);
    }

    #[test]
    fn extracts_largest_png_from_qdatastream_envelope() {
        let small = fake_png(16, 16, b"sm");
        let large = fake_png(128, 128, b"big-minecraft-icon");
        let mid = fake_png(32, 32, b"md");
        let mut stream = vec![0x00, 0x00, 0x00, 0x03, 0xff, 0xff]; // arbitrary QDataStream header
        stream.extend(&small);
        stream.extend([0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10]); // QString/QSize metadata
        stream.extend(&large);
        stream.extend([0xde, 0xad, 0xbe, 0xef]);
        stream.extend(&mid);
        stream.extend([0x00, 0x00, 0x00, 0x00]);
        assert_eq!(extract_largest_png(&stream), Some(large.as_slice()));
    }

    #[test]
    fn rejects_truncated_or_corrupt_png_streams() {
        assert_eq!(extract_largest_png(&[]), None);
        assert_eq!(extract_largest_png(b"not a png at all"), None);
        let mut trunc = fake_png(64, 64, b"data");
        trunc.truncate(trunc.len() - 4);
        assert_eq!(extract_largest_png(&trunc), None);
        // zero dimensions
        assert_eq!(extract_largest_png(&fake_png(0, 64, b"x")), None);
        // corrupt chunk after valid-looking signature followed by a real PNG
        let mut mixed = PNG_SIG.to_vec();
        mixed.extend([0, 0, 0, 1, b'B', b'A', b'D', b'!']);
        let good = fake_png(48, 48, b"ok");
        mixed.extend(&good);
        assert_eq!(extract_largest_png(&mixed), Some(good.as_slice()));
    }

    #[tokio::test]
    async fn compositor_icon_pipe_updates_window_survives_upsert_and_cleans_up() {
        use std::os::fd::FromRawFd;
        use tokio::sync::{broadcast, mpsc};

        let (events, mut rx) = broadcast::channel(16);
        let (cmd_tx, _cmd_rx) = mpsc::channel(4);
        let sh = Arc::new(Shared {
            state: Mutex::default(),
            events,
            cmd_tx,
            lamp: Default::default(),
            poll: Mutex::new(std::time::Instant::now()),
        });
        let id = format!("mc-test-{}", std::process::id());
        let mc = Window {
            id: id.clone(),
            title: "Minecraft* 1.21.4".into(),
            app: "Minecraft* 1.21.4".into(),
            wm_class: "Minecraft* 1.21.4".into(),
            wm_name: "GLFW".into(),
            ..Default::default()
        };
        sh.state.lock().unwrap().windows.push(mc.clone());

        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) }, 0);
        let read_fd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let write_fd = unsafe { OwnedFd::from_raw_fd(fds[1]) };

        let large = fake_png(128, 128, b"grass-block");
        let mut payload = vec![0, 0, 0, 2];
        payload.extend(fake_png(16, 16, b"tiny"));
        payload.extend(&large);

        read_compositor_icon(sh.clone(), &tokio::runtime::Handle::current(), id.clone(), read_fd);
        let n = unsafe { libc::write(write_fd.as_raw_fd(), payload.as_ptr().cast(), payload.len()) };
        assert_eq!(n as usize, payload.len());
        drop(write_fd);

        let ev = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
        let path = match ev {
            Event::Upsert { window } => {
                assert_eq!(window.id, id);
                assert!(!window.icon.is_empty());
                window.icon
            }
            other => panic!("unexpected event: {other:?}"),
        };
        assert_eq!(std::fs::read(&path).unwrap(), large);

        // Subsequent KWin Upsert with empty icon must keep the compositor icon
        let mut again = Window { icon: String::new(), ..mc };
        set(&sh, &mut again);
        assert_eq!(again.icon, path);

        // Window removal deletes the temporary PNG
        remove(&id);
        assert!(!Path::new(&path).exists());
    }
}
