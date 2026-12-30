//! Finished builds, unpacked: one folder per version. The one in use, the one before it, and a downloaded one.

use crate::Fail;
use crate::source::Description;
use kvarts_config::release::Release;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a person has to do for a change to take effect; the later ones include the earlier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// nothing: the shell and its daemons restart by themselves
    Live,
    /// programs that are open take it when they are started again
    Programs,
    /// KWin loads it only at login
    Login,
}

/// Files that something already running holds on to. session/install.sh restarts everything else.
const HELD: &[(&str, Effect)] = &[
    ("kwin", Effect::Login),
    ("packages/snap/kvarts", Effect::Login),
    ("session/kvarts-session", Effect::Login),
    ("session/systemd/kvarts-kwin.service", Effect::Login),
    ("session/systemd/kvarts-session.target", Effect::Login),
    ("qt", Effect::Programs),
    ("gtk/module4", Effect::Programs),
    ("menu-client", Effect::Programs),
];
/// kvarts-wmd loads its script into KWin again when it restarts, and a changed window switcher is a new one to KWin
/// (scripts/kvarts-switcher)
const FREE: &[&str] = &["kwin/scripts", "kwin/kit"];

/// What changes between two builds. An unknown one (deleted, or never kept) counts as different in everything.
pub fn effect(old: &Path, new: &Path) -> Effect {
    if !old.is_dir() || !new.is_dir() {
        return Effect::Login;
    }
    HELD.iter().filter(|(p, _)| !same(old, new, Path::new(p))).map(|(_, e)| *e).max().unwrap_or(Effect::Live)
}

fn same(old: &Path, new: &Path, at: &Path) -> bool {
    if FREE.iter().any(|f| at == Path::new(f)) || at.extension().is_some_and(|e| e == "md") {
        return true;
    }
    let (a, b) = (old.join(at), new.join(at));
    match (std::fs::read_dir(&a), std::fs::read_dir(&b)) {
        (Ok(x), Ok(y)) => {
            let names: std::collections::BTreeSet<_> = x.chain(y).flatten().map(|e| e.file_name()).collect();
            names.iter().all(|n| same(old, new, &at.join(n)))
        }
        (Err(_), Err(_)) => match (std::fs::read(&a), std::fs::read(&b)) {
            (Ok(x), Ok(y)) => x == y,
            (Err(_), Err(_)) => true, // neither has it
            _ => false,
        },
        _ => false,
    }
}

/// Unpacks the archive (its checksum is known to be right) into `to`, which appears only when it is whole.
pub fn unpack(archive: &Path, d: &Description, to: &Path) -> Result<(), Fail> {
    let new = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let done = (|| {
        let out = Command::new("tar")
            .args(["--zstd", "--no-same-owner", "--no-same-permissions", "-xf"])
            .arg(archive)
            .arg("-C")
            .arg(&new)
            .output()
            .map_err(|e| Fail::new("packages", format!("tar: {e}")))?;
        if !out.status.success() {
            return Err(Fail::new("damaged", String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        let root = new.join(format!("kvarts-{}", d.version));
        let is = Release::read(&root.join("release.toml")).unwrap_or_default();
        if (is.version.as_str(), is.commit.as_str(), is.how.as_str()) != (&d.version, &d.commit, "release") || !root.join("session/install.sh").is_file() {
            return Err(Fail::new("damaged", "the archive holds something else than its description says"));
        }
        let _ = std::fs::remove_dir_all(to);
        std::fs::rename(&root, to)?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&new);
    done
}

/// Do its programs find their libraries? Asked before anything is replaced, and after its packages are there.
pub fn fits(tree: &Path) -> Result<(), Fail> {
    let programs: Vec<PathBuf> = std::fs::read_dir(tree.join("bin"))?.flatten().map(|e| e.path()).collect();
    // built on a newer system than this one: the loader names what it cannot find
    let out = Command::new("ldd").args(&programs).output()?;
    let text = [out.stdout, out.stderr].concat();
    let text = String::from_utf8_lossy(&text);
    let mut lacks: Vec<&str> = text.lines().filter(|l| l.contains("not found")).map(str::trim).collect();
    lacks.sort();
    lacks.dedup();
    if lacks.is_empty() { Ok(()) } else { Err(Fail::new("system", lacks.join("\n"))) }
}

/// Enough room for the archive, the unpacked build, and the installed copy.
pub fn room(dir: &Path, size: u64) -> Result<(), Fail> {
    let out = Command::new("df").args(["-B1", "--output=avail"]).arg(dir).output()?;
    let free: u64 = String::from_utf8_lossy(&out.stdout).lines().nth(1).and_then(|l| l.trim().parse().ok()).unwrap_or(u64::MAX);
    let need = size.saturating_mul(9);
    if free < need { Err(Fail::new("space", format!("{} MiB more are needed", (need - free) >> 20))) } else { Ok(()) }
}

/// Deletes every folder in `dir` that is not in `keep`.
pub fn prune(dir: &Path, keep: &[&str]) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if !keep.iter().any(|k| e.file_name() == *k) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_changed_files_say_what_is_needed() {
        let d = std::env::temp_dir().join(format!("kvarts-update-effect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b) = (d.join("a"), d.join("b"));
        let put = |root: &Path, f: &str, text: &str| {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), text).unwrap();
        };
        for r in [&a, &b] {
            for f in ["kwin/glass/x.cpp", "kwin/scripts/kvarts-wm/main.js", "qt/menu/m.cpp", "shell/a.qml", "session/kvarts-session"] {
                put(r, f, "1");
            }
        }
        assert_eq!(effect(&a, &b), Effect::Live);
        put(&b, "shell/a.qml", "2");
        put(&b, "kwin/scripts/kvarts-wm/main.js", "2");
        put(&b, "kwin/README.md", "2");
        assert_eq!(effect(&a, &b), Effect::Live);
        put(&b, "qt/menu/m.cpp", "2");
        assert_eq!(effect(&a, &b), Effect::Programs);
        put(&b, "kwin/new/x.cpp", "1");
        assert_eq!(effect(&a, &b), Effect::Login);
        assert_eq!(effect(&d.join("gone"), &b), Effect::Login);
        prune(&d, &["b"]);
        assert!(!a.exists() && b.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// a path that was moved in the repository would silently stop to count
    #[test]
    fn the_held_files_exist() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for p in HELD.iter().map(|h| h.0).chain(FREE.iter().copied()) {
            assert!(root.join(p).exists(), "{p}");
        }
    }
}
