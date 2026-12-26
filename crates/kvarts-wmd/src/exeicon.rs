//! A Windows game under Wine has no .desktop file to take an icon from, but its .exe carries one. It is taken out
//! with `icoextract` (optional: without it the taskbar keeps the generic icon) and kept under ~/.cache/kvarts.

use crate::Shared;
use kvarts_proto::{Event, Window};
use std::{collections::HashSet, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};

/// apps already looked into, so that every title change does not try again
static RUNNING: AtomicUsize = AtomicUsize::new(0);
static TRIED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn cached(app: &str) -> Option<PathBuf> {
    let app = app.to_lowercase();
    if !app.ends_with(".exe") || app.len() > 200 || app.starts_with('.') || app.contains(['/', '\\', '\0']) || app.contains("..") {
        return None;
    }
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))?;
    Some(cache.join("kvarts/exe-icons").join(app + ".ico"))
}

/// Give a window of a Windows program its icon: at once when it is cached, else it follows in another event.
pub fn set(sh: &Arc<Shared>, w: &mut Window) {
    let Some(file) = cached(&w.app) else { return };
    if file.exists() {
        w.icon = file.to_string_lossy().into_owned();
        return;
    }
    // at most two extractions at a time; the rest is tried again at the app's next update
    if RUNNING.load(Ordering::SeqCst) >= 2 {
        return;
    }
    if !TRIED.lock().unwrap().get_or_insert_default().insert(w.app.clone()) {
        return;
    }
    let (sh, app, pid) = (sh.clone(), w.app.clone(), w.pid);
    RUNNING.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        struct Done;
        impl Drop for Done { fn drop(&mut self) { RUNNING.fetch_sub(1, Ordering::SeqCst); } }
        let _done = Done;
        if let Err(e) = extract(pid, &app, &file) {
            eprintln!("kvarts-wmd: no icon from {app}: {e}");
            return;
        }
        let mut st = sh.state.lock().unwrap();
        for w in st.windows.iter_mut().filter(|w| w.app == app) {
            w.icon = file.to_string_lossy().into_owned();
            let _ = sh.events.send(Event::Upsert { window: w.clone() });
        }
    });
}

fn extract(pid: u32, app: &str, file: &Path) -> anyhow::Result<()> {
    // the .exe the process has mapped: its command line holds a Windows path, this is the Linux one
    let maps = std::fs::read_to_string(format!("/proc/{pid}/maps"))?;
    let name = format!("/{}", app.to_lowercase());
    let exe = maps.lines().filter_map(|l| l.find('/').map(|i| &l[i..]))
        .find(|p| p.to_lowercase().ends_with(&name))
        .ok_or_else(|| anyhow::anyhow!("the program file is not among the files of process {pid}"))?;
    std::fs::create_dir_all(file.parent().unwrap())?;
    let all = file.with_extension("all");
    let ok = std::process::Command::new("icoextract").arg(exe).arg(&all).status()?.success();
    anyhow::ensure!(ok, "icoextract found none");
    let ico = std::fs::read(&all)?;
    let _ = std::fs::remove_file(&all);
    std::fs::write(file, largest(&ico).ok_or_else(|| anyhow::anyhow!("broken icon"))?)?;
    Ok(())
}

/// An .ico holding only the largest (then deepest) picture: Qt shows the first one, often the 16 px one.
fn largest(ico: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(ico.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(ico.get(i..i + 4)?.try_into().ok()?));
    let side = |b: u8| if b == 0 { 256u16 } else { b as u16 };
    let entry = (0..u16_at(4)? as usize)
        .filter_map(|n| ico.get(6 + 16 * n..22 + 16 * n).map(|e| (6 + 16 * n, (side(e[0]), u16::from_le_bytes([e[6], e[7]])))))
        .max_by_key(|&(_, size)| size)?.0;
    let (len, at) = (u32_at(entry + 8)? as usize, u32_at(entry + 12)? as usize);
    let mut out = vec![0, 0, 1, 0, 1, 0];
    out.extend_from_slice(ico.get(entry..entry + 12)?);
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(ico.get(at..at.checked_add(len)?)?);
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_largest_picture() {
        // two entries: 16 px "a", 256 px "bb"
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        for (side, len, at) in [(16u8, 1u32, 38u32), (0, 2, 39)] {
            ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend(len.to_le_bytes());
            ico.extend(at.to_le_bytes());
        }
        ico.extend(b"abb");
        let one = super::largest(&ico).unwrap();
        assert_eq!((one[4], one[6], &one[22..]), (1, 0, &b"bb"[..]));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn cached_only_for_plain_exe_names() {
        let ok = cached("Game.EXE");
        assert!(ok.is_some_and(|p| p.to_string_lossy().ends_with("kvarts/exe-icons/game.exe.ico")));
        for bad in ["game", "game.exe.txt", "", ".hidden.exe", "a/b.exe", "a\\b.exe", "..exe", "a..b.exe", "a\0.exe"] {
            assert!(cached(bad).is_none(), "{bad:?}");
        }
        assert!(cached(&format!("{}.exe", "a".repeat(200))).is_none());
        assert!(cached(&format!("{}.exe", "a".repeat(190))).is_some());
    }

    fn entry(side: u8, bpp: u16, len: u32, at: u32) -> Vec<u8> {
        let mut e = vec![side, side, 0, 0, 1, 0];
        e.extend(bpp.to_le_bytes());
        e.extend(len.to_le_bytes());
        e.extend(at.to_le_bytes());
        e
    }

    #[test]
    fn largest_prefers_higher_depth_on_equal_size() {
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        ico.extend(entry(32, 8, 1, 38));
        ico.extend(entry(32, 32, 1, 39));
        ico.extend(b"ab");
        let o = largest(&ico).unwrap();
        assert_eq!(&o[22..], b"b");
    }

    #[test]
    fn largest_rejects_truncated_or_empty() {
        assert!(largest(&[]).is_none());
        assert!(largest(&[0, 0, 1, 0]).is_none());
        // zero entries
        assert!(largest(&[0, 0, 1, 0, 0, 0]).is_none());
        // entry claims data beyond the file
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend(entry(16, 32, 100, 22));
        assert!(largest(&ico).is_none());
        // header claims more entries than exist
        let mut ico = vec![0, 0, 1, 0, 5, 0];
        ico.extend(entry(16, 32, 1, 22));
        ico.push(b'x');
        assert!(largest(&ico).is_some());
    }

    #[test]
    fn largest_overflowing_offsets_do_not_panic() {
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend(entry(16, 32, u32::MAX, u32::MAX));
        assert!(largest(&ico).is_none());
    }

    #[test]
    fn largest_output_is_single_entry_ico_pointing_at_22() {
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend(entry(48, 32, 3, 22));
        ico.extend(b"xyz");
        let o = largest(&ico).unwrap();
        assert_eq!(&o[..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(u32::from_le_bytes(o[18..22].try_into().unwrap()), 22);
        assert_eq!(&o[22..], b"xyz");
        assert_eq!(o[0 + 6], 48);
    }
}
