//! Package & profile exchange (docs/ARCHITECTURE.md §10):
//! - `packages.lock` (`~/.config/kvarts/packages.lock`): id, kind, version, source, commit, prev_commit, permissions.
//! - Git package install, update (with permission-expansion consent check), and rollback.
//! - Profile export (`profiles/<name>/` + `packages.lock`) and import with automatic package fetch.
//! - Git catalog (`index.toml`) sync and listing.
use crate::manifest::Manifest;
use crate::packages::{self, NeedsConsent};
use crate::slots::Slots;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lockfile {
    #[serde(default, rename = "package")]
    pub packages: Vec<LockEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockEntry {
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub version: String,
    pub source: String,
    #[serde(default)]
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogIndex {
    #[serde(default)]
    pub catalog: CatalogMeta,
    #[serde(default, rename = "package")]
    pub packages: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogMeta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: String,
    pub slot: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    pub source: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    pub kind: String,
    pub id: String,
    pub version: String,
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateReport {
    pub kind: String,
    pub id: String,
    pub old_commit: String,
    pub new_commit: String,
    pub changed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    pub profile: String,
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub errors: Vec<String>,
}

/// Base directories for package storage (`data`) and lockfile/profiles (`config`).
#[derive(Debug, Clone)]
pub struct Dirs {
    pub data: PathBuf,
    pub config: PathBuf,
}

impl Dirs {
    pub fn from_env() -> Self {
        Self { data: packages::data_home(), config: config_dir() }
    }
    pub fn user_pkg_dir(&self, kind: &str) -> PathBuf {
        self.data.join("kvarts").join(kind)
    }
    pub fn lockfile(&self) -> PathBuf {
        self.config.join("packages.lock")
    }
    pub fn profiles_dir(&self) -> PathBuf {
        self.config.join("profiles")
    }
    pub fn catalog_dir(&self) -> PathBuf {
        self.data.join("kvarts/catalog")
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("KVARTS_CONFIG_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".config")
        });
    base.join("kvarts")
}

pub fn lockfile_path() -> PathBuf {
    config_dir().join("packages.lock")
}

pub fn catalog_dir() -> PathBuf {
    packages::data_home().join("kvarts/catalog")
}

impl Lockfile {
    pub fn load() -> Self {
        Self::load_from(&lockfile_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&lockfile_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("lock.part");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn find(&self, kind: &str, id: &str) -> Option<&LockEntry> {
        self.packages.iter().find(|p| p.kind == kind && p.id == id)
    }

    pub fn upsert(&mut self, entry: LockEntry) {
        if let Some(existing) = self.packages.iter_mut().find(|p| p.kind == entry.kind && p.id == entry.id) {
            *existing = entry;
        } else {
            self.packages.push(entry);
            self.packages.sort_by(|a, b| (&a.kind, &a.id).cmp(&(&b.kind, &b.id)));
        }
    }

    pub fn remove(&mut self, kind: &str, id: &str) -> bool {
        let before = self.packages.len();
        self.packages.retain(|p| !(p.kind == kind && p.id == id));
        self.packages.len() != before
    }
}

impl CatalogIndex {
    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str(text).context("invalid catalog index.toml")
    }
}

fn validate_source(source: &str) -> Result<()> {
    let s = source.trim();
    if s.is_empty() || s.starts_with('-') || s.contains('\n') || s.contains('\0') {
        bail!("invalid git source: {source:?}");
    }
    Ok(())
}

fn validate_id(id: &str) -> Result<()> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") || id.starts_with('.') {
        bail!("invalid package id: {id:?}");
    }
    Ok(())
}

fn git_out(args: &[&str], dir: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.arg("-C").arg(d);
    }
    // nobody can answer a question here, and a server that stopped sending must not hold us for ever
    cmd.env("GIT_TERMINAL_PROMPT", "0").args(["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=30"]);
    let out = cmd.args(args).output().context("failed to run git")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!("git {}: {}", args.first().copied().unwrap_or(""), err);
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn kind_for_slot(slot_id: &str) -> Option<String> {
    Slots::load().get(slot_id).map(|s| s.kind.clone())
}

/// Permissions present in `new_perms` that were not in `old_perms`.
pub fn expanded_permissions(old_perms: &[String], new_perms: &[String]) -> Vec<String> {
    new_perms.iter().filter(|p| !old_perms.contains(p)).cloned().collect()
}

/// what has to be agreed to before a downloaded package is installed; a rice also gets its whole check here
fn asks(dir: &Path, kind: &str, m: &Manifest) -> Result<Vec<crate::rice::Ask>> {
    if kind == "rices" {
        crate::rice::incoming(dir)?;
        return Ok(crate::rice::asks(dir));
    }
    if m.permissions.is_empty() {
        return Ok(vec![]);
    }
    Ok(vec![crate::rice::Ask { id: m.id.clone(), name: m.name.get(&crate::i18n::current().lang), permissions: m.permissions.clone() }])
}

/// a copy of the installed package at `commit`, checked; it takes the package's place in one step
fn at_commit(dir: &Path, commit: &str) -> Result<PathBuf> {
    let tmp = packages::secure_tmp()?.join("p");
    packages::copy_dir(dir, &tmp)?;
    git_out(&["reset", "--hard", "--quiet", commit], Some(&tmp))?;
    packages::sanitize(&tmp, 0, &mut 0, &mut 0)?;
    Ok(tmp)
}

/// Clone a package from git, validate its `kvarts.toml`, check permissions, install it under
/// `~/.local/share/kvarts/<kind>/<id>`, and record it in `packages.lock`.
pub fn install_git(source: &str, kind_hint: Option<&str>, accept: bool) -> Result<InstallReport> {
    install_git_in(&Dirs::from_env(), source, kind_hint, accept)
}

pub fn install_git_in(dirs: &Dirs, source: &str, kind_hint: Option<&str>, accept: bool) -> Result<InstallReport> {
    validate_source(source)?;
    let tmp = std::env::temp_dir().join(format!(
        "kvarts-git-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
    ));
    let res = (|| -> Result<InstallReport> {
        git_out(&["clone", "--quiet", "--", source, &tmp.to_string_lossy()], None)?;
        packages::sanitize(&tmp, 0, &mut 0, &mut 0)?;
        let m = Manifest::read(&tmp).ok_or_else(|| anyhow::anyhow!("missing or unreadable kvarts.toml in {source}"))?;
        let kind = match kind_hint {
            Some(k) if !k.is_empty() => k.to_string(),
            _ if crate::rice::is_rice(&tmp) => "rices".to_string(),
            _ => kind_for_slot(&m.slot).ok_or_else(|| anyhow::anyhow!("unknown slot {:?} in kvarts.toml", m.slot))?,
        };
        if let Some(prob) = m.problem(&kind) {
            bail!("{}: {prob}", m.id);
        }
        validate_id(&m.id)?;
        let asking = asks(&tmp, &kind, &m)?;
        if !accept && !asking.is_empty() {
            return Err(NeedsConsent(asking.into_iter().map(|a| (a.name, a.permissions)).collect()).into());
        }
        let commit = git_out(&["rev-parse", "HEAD"], Some(&tmp))?;
        packages::copy_dir_keeping(&tmp, &dirs.user_pkg_dir(&kind).join(&m.id), kind == "rices")?;

        let mut lock = Lockfile::load_from(&dirs.lockfile());
        lock.upsert(LockEntry {
            kind: kind.clone(),
            id: m.id.clone(),
            version: m.version.clone(),
            source: source.to_string(),
            commit: commit.clone(),
            prev_commit: None,
            permissions: m.permissions.clone(),
        });
        lock.save_to(&dirs.lockfile())?;

        Ok(InstallReport { kind, id: m.id, version: m.version, commit })
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Update an installed git package. If the incoming version requests any permissions that were not
/// previously granted, refuses with `NeedsConsent` unless `accept` is true — without touching files.
pub fn update_git(kind: &str, id: &str, accept: bool) -> Result<UpdateReport> {
    update_git_in(&Dirs::from_env(), kind, id, accept)
}

pub fn update_git_in(dirs: &Dirs, kind: &str, id: &str, accept: bool) -> Result<UpdateReport> {
    validate_id(id)?;
    let dir = dirs.user_pkg_dir(kind).join(id);
    if !dir.join(".git").exists() {
        bail!("{kind}/{id} is not a git-installed package");
    }
    let old_commit = git_out(&["rev-parse", "HEAD"], Some(&dir))?;
    git_out(&["fetch", "--quiet"], Some(&dir))?;
    let new_commit = git_out(&["rev-parse", "FETCH_HEAD"], Some(&dir))?;
    if old_commit == new_commit {
        return Ok(UpdateReport { kind: kind.into(), id: id.into(), old_commit, new_commit, changed: false });
    }

    // the new version is built and checked aside; the installed one is touched only by the last step
    let tmp = at_commit(&dir, &new_commit)?;
    let res = (|| -> Result<Manifest> {
        let incoming = Manifest::read(&tmp).ok_or_else(|| anyhow::anyhow!("incoming update has no kvarts.toml"))?;
        if let Some(prob) = incoming.problem(kind) {
            bail!("{kind}/{id}: incoming update cannot run ({prob})");
        }
        if incoming.id != id {
            bail!("{kind}/{id}: incoming update calls itself {:?}", incoming.id);
        }
        let old = Manifest::read(&dir).unwrap_or_default();
        let old = if kind == "rices" { crate::rice::asks(&dir) } else { vec![crate::rice::Ask { id: incoming.id.clone(), name: String::new(), permissions: old.permissions }] };
        let added = crate::rice::asks_more(&old, &asks(&tmp, kind, &incoming)?);
        if !accept && !added.is_empty() {
            return Err(NeedsConsent(added.into_iter().map(|a| (a.name, a.permissions)).collect()).into());
        }
        packages::copy_dir_keeping(&tmp, &dir, kind == "rices")?;
        Ok(incoming)
    })();
    let _ = tmp.parent().map(packages::remove_path);
    let incoming = res?;
    let mut lock = Lockfile::load_from(&dirs.lockfile());
    let source = lock
        .find(kind, id)
        .map(|e| e.source.clone())
        .or_else(|| git_out(&["remote", "get-url", "origin"], Some(&dir)).ok())
        .unwrap_or_default();
    lock.upsert(LockEntry {
        kind: kind.into(),
        id: id.into(),
        version: incoming.version,
        source,
        commit: new_commit.clone(),
        prev_commit: Some(old_commit.clone()),
        permissions: incoming.permissions,
    });
    lock.save_to(&dirs.lockfile())?;
    Ok(UpdateReport { kind: kind.into(), id: id.into(), old_commit, new_commit, changed: true })
}

/// Roll a git-installed package back to its previous commit recorded in `packages.lock`.
pub fn rollback_git(kind: &str, id: &str) -> Result<UpdateReport> {
    rollback_git_in(&Dirs::from_env(), kind, id)
}

pub fn rollback_git_in(dirs: &Dirs, kind: &str, id: &str) -> Result<UpdateReport> {
    validate_id(id)?;
    let dir = dirs.user_pkg_dir(kind).join(id);
    if !dir.join(".git").exists() {
        bail!("{kind}/{id} is not a git-installed package");
    }
    let mut lock = Lockfile::load_from(&dirs.lockfile());
    let prev = lock
        .find(kind, id)
        .and_then(|e| e.prev_commit.clone())
        .ok_or_else(|| anyhow::anyhow!("no previous commit recorded for {kind}/{id}"))?;
    let cur = git_out(&["rev-parse", "HEAD"], Some(&dir))?;
    let tmp = at_commit(&dir, &prev)?;
    let res = packages::copy_dir_keeping(&tmp, &dir, kind == "rices");
    let _ = tmp.parent().map(packages::remove_path);
    res?;
    let m = Manifest::read(&dir).unwrap_or_default();
    let source = lock.find(kind, id).map(|e| e.source.clone()).unwrap_or_default();
    lock.upsert(LockEntry {
        kind: kind.into(),
        id: id.into(),
        version: m.version,
        source,
        commit: prev.clone(),
        prev_commit: Some(cur.clone()),
        permissions: m.permissions,
    });
    lock.save_to(&dirs.lockfile())?;
    Ok(UpdateReport { kind: kind.into(), id: id.into(), old_commit: cur, new_commit: prev, changed: true })
}

/// Export `profiles/<profile>/` + `packages.lock` into `out_dir`.
pub fn export_profile(profile: &str, out_dir: &Path) -> Result<()> {
    export_profile_in(&Dirs::from_env(), profile, out_dir)
}

pub fn export_profile_in(dirs: &Dirs, profile: &str, out_dir: &Path) -> Result<()> {
    validate_id(profile)?;
    let src = dirs.profiles_dir().join(profile);
    if !src.is_dir() {
        bail!("profile {profile:?} does not exist at {}", src.display());
    }
    std::fs::create_dir_all(out_dir)?;
    let dst_prof = out_dir.join("profile");
    if dst_prof.exists() {
        std::fs::remove_dir_all(&dst_prof)?;
    }
    copy_tree(&src, &dst_prof)?;
    let lock = Lockfile::load_from(&dirs.lockfile());
    lock.save_to(&out_dir.join("packages.lock"))?;
    let meta = format!("name = {:?}\n", profile);
    std::fs::write(out_dir.join("kvarts-profile.toml"), meta)?;
    Ok(())
}

/// Import a previously exported profile directory and fetch any missing git packages listed in its `packages.lock`.
pub fn import_profile(from_dir: &Path, target_name: Option<&str>, accept: bool) -> Result<ImportReport> {
    import_profile_in(&Dirs::from_env(), from_dir, target_name, accept)
}

pub fn import_profile_in(dirs: &Dirs, from_dir: &Path, target_name: Option<&str>, accept: bool) -> Result<ImportReport> {
    let src_prof = from_dir.join("profile");
    if !src_prof.is_dir() {
        bail!("{} does not contain a profile/ directory", from_dir.display());
    }
    let name = match target_name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => {
            let meta = std::fs::read_to_string(from_dir.join("kvarts-profile.toml")).unwrap_or_default();
            toml::from_str::<toml::Value>(&meta)
                .ok()
                .and_then(|v| v.get("name")?.as_str().map(String::from))
                .unwrap_or_else(|| "imported".into())
        }
    };
    validate_id(&name)?;
    let dst_prof = dirs.profiles_dir().join(&name);
    if dst_prof.exists() {
        std::fs::remove_dir_all(&dst_prof)?;
    }
    copy_tree(&src_prof, &dst_prof)?;

    let mut report = ImportReport { profile: name, ..Default::default() };
    let lock = Lockfile::load_from(&from_dir.join("packages.lock"));
    for entry in lock.packages {
        let dest = dirs.user_pkg_dir(&entry.kind).join(&entry.id);
        if dest.exists() {
            report.skipped.push(format!("{}/{}", entry.kind, entry.id));
            continue;
        }
        match install_git_in(dirs, &entry.source, Some(&entry.kind), accept) {
            Ok(r) => {
                // Pin to exported commit if available in the cloned repo
                if !entry.commit.is_empty() && entry.commit != r.commit {
                    let pkg_dir = dirs.user_pkg_dir(&r.kind).join(&r.id);
                    let _ = git_out(&["checkout", "--quiet", &entry.commit], Some(&pkg_dir));
                }
                report.installed.push(format!("{}/{}", r.kind, r.id));
            }
            Err(e) => report.errors.push(format!("{}/{}: {e}", entry.kind, entry.id)),
        }
    }
    Ok(report)
}

/// Clone or pull a git catalog repository containing `index.toml` into `~/.local/share/kvarts/catalog/`.
pub fn sync_catalog(repo_url: &str) -> Result<CatalogIndex> {
    validate_source(repo_url)?;
    let dir = catalog_dir();
    if dir.join(".git").exists() {
        let cur = git_out(&["remote", "get-url", "origin"], Some(&dir)).unwrap_or_default();
        if cur == repo_url {
            git_out(&["pull", "--ff-only", "--quiet"], Some(&dir))?;
        } else {
            std::fs::remove_dir_all(&dir)?;
            if let Some(p) = dir.parent() {
                std::fs::create_dir_all(p)?;
            }
            git_out(&["clone", "--depth", "1", "--quiet", "--", repo_url, &dir.to_string_lossy()], None)?;
        }
    } else {
        if let Some(p) = dir.parent() {
            std::fs::create_dir_all(p)?;
        }
        git_out(&["clone", "--depth", "1", "--quiet", "--", repo_url, &dir.to_string_lossy()], None)?;
    }
    load_catalog().ok_or_else(|| anyhow::anyhow!("catalog repository has no valid index.toml"))
}

pub fn load_catalog() -> Option<CatalogIndex> {
    let text = std::fs::read_to_string(catalog_dir().join("index.toml")).ok()?;
    CatalogIndex::parse(&text).ok()
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_tree(&from, &to)?;
        } else if ty.is_file() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_git_pkg(dir: &Path, id: &str, version: &str, perms: &[&str]) -> String {
        std::fs::create_dir_all(dir).unwrap();
        let perms_toml = perms.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>().join(", ");
        std::fs::write(
            dir.join("kvarts.toml"),
            format!("id = {id:?}\nversion = {version:?}\napi = 1\nslot = \"widget\"\nname = \"Demo\"\npermissions = [{perms_toml}]\n"),
        )
        .unwrap();
        std::fs::write(dir.join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        if !dir.join(".git").exists() {
            git_out(&["init", "-q"], Some(dir)).unwrap();
            git_out(&["config", "user.email", "test@kvarts.local"], Some(dir)).unwrap();
            git_out(&["config", "user.name", "Kvarts Test"], Some(dir)).unwrap();
        }
        git_out(&["add", "."], Some(dir)).unwrap();
        git_out(&["commit", "-q", "-m", version], Some(dir)).unwrap();
        git_out(&["rev-parse", "HEAD"], Some(dir)).unwrap()
    }

    #[test]
    fn git_install_update_permission_expansion_rollback_and_profile_transfer() {
        let root = std::env::temp_dir().join(format!("kvarts-ex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = Dirs { data: root.join("data"), config: root.join("config") };
        let repo = root.join("remote-pkg");
        std::fs::create_dir_all(&dirs.data).unwrap();
        std::fs::create_dir_all(&dirs.config).unwrap();

        // 1. Install requires consent when package asks for permissions
        let c1 = make_git_pkg(&repo, "demo-w", "1.0.0", &["network"]);
        let err = install_git_in(&dirs, repo.to_str().unwrap(), None, false).unwrap_err();
        assert!(err.downcast_ref::<NeedsConsent>().is_some());

        // 2. Install with accept=true succeeds and writes packages.lock
        let r = install_git_in(&dirs, repo.to_str().unwrap(), None, true).unwrap();
        assert_eq!((r.kind.as_str(), r.id.as_str(), r.commit.as_str()), ("widgets", "demo-w", c1.as_str()));
        let lock = Lockfile::load_from(&dirs.lockfile());
        assert_eq!(lock.packages.len(), 1);
        assert_eq!(lock.packages[0].version, "1.0.0");

        // 3. Update that expands permissions is refused without accept=true
        let c2 = make_git_pkg(&repo, "demo-w", "1.1.0", &["network", "session"]);
        let err = update_git_in(&dirs, "widgets", "demo-w", false).unwrap_err();
        let consent = err.downcast_ref::<NeedsConsent>().expect("expected NeedsConsent on permission expansion");
        assert_eq!(consent.0[0].1, vec!["session".to_string()]);

        // 4. Update with accept=true succeeds and records prev_commit
        let u = update_git_in(&dirs, "widgets", "demo-w", true).unwrap();
        assert!(u.changed);
        assert_eq!(u.old_commit, c1);
        assert_eq!(u.new_commit, c2);

        // 5. Rollback returns to c1
        let rb = rollback_git_in(&dirs, "widgets", "demo-w").unwrap();
        assert_eq!(rb.new_commit, c1);

        // 6. Export profile + packages.lock, wipe installed pkg, import profile -> refetches package!
        let prof_dir = dirs.profiles_dir().join("default");
        std::fs::create_dir_all(&prof_dir).unwrap();
        std::fs::write(prof_dir.join("config.toml"), "[general]\nclock24 = false\n").unwrap();
        let export_dir = root.join("exported");
        export_profile_in(&dirs, "default", &export_dir).unwrap();
        std::fs::remove_dir_all(dirs.user_pkg_dir("widgets").join("demo-w")).unwrap();

        let imp = import_profile_in(&dirs, &export_dir, Some("restored"), true).unwrap();
        assert_eq!(imp.profile, "restored");
        assert_eq!(imp.installed, vec!["widgets/demo-w"]);
        assert!(imp.errors.is_empty());
        assert!(dirs.user_pkg_dir("widgets").join("demo-w/Main.qml").is_file());
        assert!(dirs.profiles_dir().join("restored/config.toml").is_file());

        // 7. Catalog index.toml parsing
        let cat = CatalogIndex::parse(
            "[catalog]\nname = \"Community\"\n\n[[package]]\nid = \"demo-w\"\nslot = \"widget\"\nsource = \"https://example.com/demo.git\"\n",
        )
        .unwrap();
        assert_eq!(cat.catalog.name, "Community");
        assert_eq!(cat.packages[0].id, "demo-w");

        // 8. A rice is listed in the same index, and installs the same way: its code is asked about first
        let id = format!("shared-rice-{}", std::process::id());
        let rice = root.join("remote-rice");
        let panel = rice.join("packages/panels").join(&id);
        std::fs::create_dir_all(&panel).unwrap();
        std::fs::write(panel.join("kvarts.toml"), format!("id = \"{id}\"\nslot = \"panel\"\napi = 1\nname = \"Bar\"\n")).unwrap();
        std::fs::write(panel.join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        std::fs::write(rice.join("kvarts.toml"), format!("id = \"{id}\"\napi = 1\nkind = \"rice\"\n")).unwrap();
        for args in [&["init", "-q"][..], &["config", "user.email", "test@kvarts.local"], &["config", "user.name", "Kvarts Test"], &["add", "."], &["commit", "-q", "-m", "1"]] {
            git_out(args, Some(&rice)).unwrap();
        }
        let listed = CatalogIndex::parse(&format!("[[package]]\nid = \"{id}\"\nslot = \"rice\"\nsource = {:?}\n", rice.to_str().unwrap())).unwrap();
        let err = install_git_in(&dirs, &listed.packages[0].source, None, false).unwrap_err();
        assert!(err.downcast_ref::<NeedsConsent>().is_some(), "{err:#}");
        let r = install_git_in(&dirs, &listed.packages[0].source, None, true).unwrap();
        assert_eq!((r.kind.as_str(), r.id.as_str()), ("rices", id.as_str()));
        assert!(dirs.user_pkg_dir("rices").join(&id).join("packages/panels").is_dir());

        let _ = std::fs::remove_dir_all(&root);
    }
}
