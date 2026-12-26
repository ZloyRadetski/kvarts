//! What a file has beside its contents: tags, and that it was opened lately.
//!
//! Tags live in the file itself, in the extended attribute `user.xdg.tags` of freedesktop.org, so they follow it when
//! it is moved and Dolphin shows them too. Which files have one is remembered in a list, for "everything with this
//! tag" must not read the whole disk; the list is only a hint, the file has the last word.
use crate::fs;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

/// The tags the manager knows; the others of a file are kept as they are
pub const TAGS: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "grey"];
const ATTR: &std::ffi::CStr = c"user.xdg.tags";
const RECENT: usize = 200;

fn state(name: &str) -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| fs::home_dir().join(".local/state"));
    base.join("kvarts").join(name)
}

fn save(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = kvarts_config::store::write_atomic(path, text) {
        eprintln!("kvarts-filed: {}: {e}", path.display());
    }
}

// ---- Tags ------------------------------------------------------------------------------------------------------

fn all_tags(path: &Path) -> Vec<String> {
    let Ok(c) = CString::new(path.as_os_str().as_bytes()) else { return vec![] };
    let mut buf = [0u8; 1024];
    let n = unsafe { libc::getxattr(c.as_ptr(), ATTR.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    if n <= 0 {
        return vec![];
    }
    String::from_utf8_lossy(&buf[..n as usize]).split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

/// Those of our own
pub fn tags(path: &Path) -> Vec<String> {
    all_tags(path).iter().map(|t| t.to_lowercase()).filter(|t| TAGS.contains(&t.as_str())).collect()
}

fn write_tags(path: &Path, tags: &[String]) -> std::io::Result<()> {
    let c = CString::new(path.as_os_str().as_bytes())?;
    let res = if tags.is_empty() {
        unsafe { libc::removexattr(c.as_ptr(), ATTR.as_ptr()) }
    } else {
        let text = tags.join(",");
        unsafe { libc::setxattr(c.as_ptr(), ATTR.as_ptr(), text.as_ptr().cast(), text.len(), 0) }
    };
    let e = std::io::Error::last_os_error();
    if res == 0 || tags.is_empty() && e.raw_os_error() == Some(libc::ENODATA) { Ok(()) } else { Err(e) }
}

/// Put a tag on these files or take it off. The first failure is told, the others are still done
pub fn set_tag(paths: &[String], tag: &str, on: bool) -> Result<(), String> {
    if !TAGS.contains(&tag) {
        return Err(fs::say("There is no tag “{name}”", tag));
    }
    let mut failed = None;
    let mut marked = vec![];
    for raw in paths {
        let path = fs::expand_tilde(raw);
        let mut now = all_tags(&path);
        now.retain(|t| !t.eq_ignore_ascii_case(tag));
        if on {
            let mut name = tag.to_string();
            name[..1].make_ascii_uppercase();
            now.push(name);
        }
        match write_tags(&path, &now) {
            Ok(()) if on => marked.push(path.display().to_string()),
            Ok(()) => {}
            Err(e) if e.raw_os_error() == Some(libc::EOPNOTSUPP) => failed = Some(kvarts_config::i18n::tr("This disk cannot keep tags")),
            Err(e) => failed = Some(fs::why(&e)),
        }
    }
    note_tagged(marked);
    failed.map_or(Ok(()), Err)
}

/// A copy keeps the tags of the original
pub fn copy_tags(src: &Path, dst: &Path) {
    let tags = all_tags(src);
    if !tags.is_empty() {
        let _ = write_tags(dst, &tags);
    }
}

fn index() -> &'static Mutex<BTreeSet<String>> {
    static INDEX: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let text = std::fs::read_to_string(state("file-tags.json")).unwrap_or_default();
        Mutex::new(serde_json::from_str(&text).unwrap_or_default())
    })
}

fn save_index(set: &BTreeSet<String>) {
    save(&state("file-tags.json"), &serde_json::to_string(set).unwrap_or_default());
}

/// These files were seen with a tag
pub fn note_tagged(paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    let mut set = index().lock().unwrap();
    let before = set.len();
    set.extend(paths);
    if set.len() != before {
        save_index(&set);
    }
}

pub fn tagged(tag: &str) -> Vec<PathBuf> {
    let known: Vec<PathBuf> = index().lock().unwrap().iter().map(PathBuf::from).collect();
    let mut gone = vec![];
    let mut out = vec![];
    for p in known {
        // a file on a disk that is not there now is not forgotten: only one whose folder is there
        if p.symlink_metadata().is_err() {
            if p.parent().is_some_and(Path::is_dir) {
                gone.push(p.display().to_string());
            }
            continue;
        }
        let has = tags(&p);
        if has.is_empty() {
            gone.push(p.display().to_string());
        } else if has.iter().any(|t| t == tag) {
            out.push(p);
        }
    }
    if !gone.is_empty() {
        let mut set = index().lock().unwrap();
        set.retain(|p| !gone.contains(p));
        save_index(&set);
    }
    out
}

// ---- Opened lately ---------------------------------------------------------------------------------------------

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Recent {
    /// nothing opened before this is shown
    cleared: i64,
    opened: BTreeMap<String, i64>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn recent_file() -> PathBuf {
    state("recent-files.json")
}

fn load_recent() -> Recent {
    std::fs::read_to_string(recent_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

static WRITING: Mutex<()> = Mutex::new(());

pub fn opened(path: &str) {
    let _one = WRITING.lock().unwrap();
    let mut r = load_recent();
    r.opened.insert(path.to_string(), now());
    while r.opened.len() > RECENT {
        let Some(oldest) = r.opened.iter().min_by_key(|(_, t)| **t).map(|(p, _)| p.clone()) else { break };
        r.opened.remove(&oldest);
    }
    save(&recent_file(), &serde_json::to_string(&r).unwrap_or_default());
}

/// Forget what was opened. The list other programs keep is theirs: it is not touched, its old lines are not shown
pub fn clear_recent() {
    let _one = WRITING.lock().unwrap();
    save(&recent_file(), &serde_json::to_string(&Recent { cleared: now(), ..Recent::default() }).unwrap_or_default());
}

/// `2026-12-26T10:20:30Z` (with or without parts of a second), always in UTC
fn stamp(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i32>().ok();
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (tm.tm_year, tm.tm_mon, tm.tm_mday) = (n(0..4)? - 1900, n(5..7)? - 1, n(8..10)?);
    (tm.tm_hour, tm.tm_min, tm.tm_sec) = (n(11..13)?, n(14..16)?, n(17..19)?);
    Some(unsafe { libc::timegm(&mut tm) })
}

/// The list GTK and Qt programs keep (`recently-used.xbel`)
fn of_programs(text: &str) -> Vec<(PathBuf, i64)> {
    let field = |tag: &str, name: &str| {
        let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let to = tag[from..].find('"')? + from;
        Some(tag[from..to].replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">"))
    };
    text.split("<bookmark ")
        .skip(1)
        .filter_map(|b| {
            let tag = format!(" {}", b.split('>').next()?);
            let path = kvarts_proto::uri::local(&field(&tag, "href")?)?;
            let at = [field(&tag, "visited"), field(&tag, "modified")].into_iter().flatten().filter_map(|s| stamp(&s)).max()?;
            Some((path, at))
        })
        .collect()
}

/// Newest first
pub fn recent() -> Vec<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| fs::home_dir().join(".local/share"));
    let r = load_recent();
    let mut at: HashMap<PathBuf, i64> = r.opened.into_iter().map(|(p, t)| (p.into(), t)).collect();
    for (p, t) in of_programs(&std::fs::read_to_string(data.join("recently-used.xbel")).unwrap_or_default()) {
        let e = at.entry(p).or_insert(t);
        *e = t.max(*e);
    }
    let mut list: Vec<(PathBuf, i64)> = at.into_iter().filter(|(_, t)| *t > r.cleared).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.into_iter().map(|(p, _)| p).filter(|p| p.is_file()).take(RECENT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list_of_other_programs() {
        let text = r#"<xbel><bookmark href="file:///a%20b/x&amp;y.txt" added="2026-01-01T00:00:00Z" modified="2026-01-02T00:00:00.5Z" visited="1970-01-01T00:00:59Z">
            <info/></bookmark><bookmark href="https://example.org/" modified="2026-01-02T00:00:00Z"/></xbel>"#;
        assert_eq!(of_programs(text), vec![(PathBuf::from("/a b/x&y.txt"), 1767312000)]);
    }

    #[test]
    fn a_foreign_tag_survives() {
        let f = std::env::temp_dir().join(format!("kvarts-filed-tags-{}", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        // tmpfs of an old kernel keeps none
        if write_tags(&f, &["Work".into(), "Red".into()]).is_ok() {
            assert_eq!(tags(&f), ["red"]);
            let copy = f.with_extension("copy");
            std::fs::write(&copy, "x").unwrap();
            copy_tags(&f, &copy);
            assert_eq!(all_tags(&copy), ["Work", "Red"]);
            write_tags(&f, &[]).unwrap();
            write_tags(&f, &[]).unwrap();
            assert!(tags(&f).is_empty());
            let _ = std::fs::remove_file(copy);
        }
        let _ = std::fs::remove_file(f);
    }
}
