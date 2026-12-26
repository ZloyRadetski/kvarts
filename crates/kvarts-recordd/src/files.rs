//! Where clips go and what they are called.
use crate::settings::Settings;
use std::{
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

const REPLAY: &str = "Replay ";
const RECORDING: &str = "Recording ";
/// less free space than this and nothing is written: a full disk breaks more than a clip
pub const MIN_FREE: u64 = 1 << 30;

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// XDG_VIDEOS_DIR of `user-dirs.dirs`
fn videos(user_dirs: &str, home: &Path) -> PathBuf {
    let dir = user_dirs.lines().find_map(|l| l.trim().strip_prefix("XDG_VIDEOS_DIR=")).map(|v| v.trim_matches('"'));
    match dir {
        Some(d) if d.starts_with("$HOME/") => home.join(&d[6..]),
        Some(d) if d.starts_with('/') => d.into(),
        _ => home.join("Videos"),
    }
}

pub fn folder(s: &Settings) -> PathBuf {
    let set = s.folder.trim();
    if let Some(rest) = set.strip_prefix("~/") {
        return home().join(rest);
    }
    if set.starts_with('/') {
        return set.into();
    }
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    let base = videos(&std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default(), &home());
    base.join(if base.ends_with("Видео") { "Записи экрана" } else { "Recordings" })
}

/// the folder, made and checked: writable, with room
pub fn ready_folder(s: &Settings) -> io::Result<PathBuf> {
    let dir = folder(s);
    std::fs::create_dir_all(&dir)?;
    if free(&dir)? < MIN_FREE {
        return Err(io::Error::from_raw_os_error(libc::ENOSPC));
    }
    Ok(dir)
}

pub fn free(dir: &Path) -> io::Result<u64> {
    let c = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes())?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(st.f_bavail as u64 * st.f_frsize as u64)
}

fn stamp() -> String {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
    }
}

/// a name nobody has yet
pub fn name(dir: &Path, replay: bool) -> PathBuf {
    let stem = format!("{}{}", if replay { REPLAY } else { RECORDING }, stamp());
    (1..).map(|n| dir.join(if n == 1 { format!("{stem}.mp4") } else { format!("{stem} ({n}).mp4") })).find(|p| !p.exists()).unwrap()
}

/// is it a clip this daemon named: only those are ever deleted
fn is_replay(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(REPLAY).and_then(|r| r.strip_suffix(".mp4")) else { return false };
    let b = rest.as_bytes();
    b.len() >= 19 && b[..19].iter().zip(b"0000-00-00 00-00-00").all(|(c, p)| if *p == b'0' { c.is_ascii_digit() } else { c == p })
}

/// Delete the oldest replays until they fit; ordinary recordings, renamed clips and the newest one stay.
pub fn trim(dir: &Path, limit_gb: u32, newest: &Path) {
    if limit_gb == 0 {
        return;
    }
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let mut clips: Vec<(SystemTime, u64, PathBuf)> = list
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_str().is_some_and(is_replay))
        .filter_map(|e| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path()))))
        .collect();
    clips.sort();
    let mut total: u64 = clips.iter().map(|c| c.1).sum();
    for (_, size, path) in clips {
        if total <= (limit_gb as u64) << 30 {
            break;
        }
        if path != newest && std::fs::remove_file(&path).is_ok() {
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_videos_folder() {
        let h = Path::new("/home/u");
        assert_eq!(videos("# x\nXDG_VIDEOS_DIR=\"$HOME/Видео\"\n", h), h.join("Видео"));
        assert_eq!(videos("XDG_VIDEOS_DIR=\"/data/v\"", h), Path::new("/data/v"));
        assert_eq!(videos("", h), h.join("Videos"));
    }

    #[test]
    fn deletes_only_its_own_replays() {
        assert!(is_replay("Replay 2026-12-22 14-30-05.mp4"));
        assert!(is_replay("Replay 2026-12-22 14-30-05 (2).mp4"));
        assert!(!is_replay("Replay of the final.mp4"));
        assert!(!is_replay("Recording 2026-12-22 14-30-05.mp4"));

        let dir = std::env::temp_dir().join(format!("kvarts-recordd-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // sparse files: nothing is really written
        let file = |n: &str, age: u64| {
            let f = std::fs::File::create(dir.join(n)).unwrap();
            f.set_len(1 << 30).unwrap();
            f.set_modified(SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
        };
        file("Replay 2026-01-01 00-00-00.mp4", 300);
        file("Replay 2026-01-02 00-00-00.mp4", 200);
        file("Recording 2026-01-01 00-00-00.mp4", 900);
        file("mine.mp4", 900);
        trim(&dir, 1, &dir.join("Replay 2026-01-02 00-00-00.mp4"));
        let left = std::fs::read_dir(&dir).unwrap().count();
        let old = dir.join("Replay 2026-01-01 00-00-00.mp4").exists();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(left == 3 && !old);
    }

    #[test]
    fn names_do_not_repeat() {
        let p = name(Path::new("/nonexistent"), true);
        assert!(is_replay(p.file_name().unwrap().to_str().unwrap()));
    }
}
