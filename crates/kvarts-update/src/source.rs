//! Where updates come from: the releases at GitHub. GitHub is only the place they lie at; what is trusted is the
//! signature under the description of a release, made on the maintainer's computer (docs/RELEASING.md).

use crate::Fail;
use kvarts_config::{net, release::Version};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const REPO: &str = "ZloyRadetski/kvarts";
/// the keys this Kvarts came with; the next one brings its own
const SIGNERS: &str = include_str!("../../../packaging/release/allowed_signers");

/// `kvarts-VERSION.toml`: the signed text. It names the archive by its contents.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Description {
    pub format: u32,
    pub version: String,
    pub commit: String,
    pub date: String,
    pub arch: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub notes_en: String,
    #[serde(default)]
    pub notes_ru: String,
}

#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// The newest version in the list of GitHub that is above `own` and has everything an update needs.
fn newest(list: &[Listed], own: Version, early: bool) -> Option<(Version, String)> {
    list.iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let name = r.tag_name.strip_prefix('v')?;
            let has = |end: &str| r.assets.iter().any(|a| a.name == format!("kvarts-{name}{end}"));
            (has(".toml") && has(".toml.sig")).then_some((Version::parse(name)?, name.to_string()))
        })
        .filter(|(v, _)| *v > own && (early || !v.is_early()))
        .max_by_key(|(v, _)| *v)
}

fn url(version: &str, file: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{file}")
}

/// Asks GitHub; `None` when there is nothing newer.
pub fn find(own: Version, early: bool, scratch: &Path) -> Result<Option<Description>, Fail> {
    let within = Duration::from_secs(30);
    let list = net::get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=30"), 8_000_000, within)?;
    let list: Vec<Listed> = serde_json::from_slice(&list).map_err(|e| Fail::new("network", format!("GitHub answered something else: {e}")))?;
    let Some((_, version)) = newest(&list, own, early) else { return Ok(None) };
    let name = format!("kvarts-{version}.toml");
    let text = net::get(&url(&version, &name), 1_000_000, within)?;
    let sig = net::get(&url(&version, &format!("{name}.sig")), 100_000, within)?;
    verify(&text, &sig, SIGNERS, scratch)?;
    read(&text, &version).map(Some)
}

/// Is `text` signed by one of ours? `scratch` is a folder of our own for the files ssh-keygen wants.
fn verify(text: &[u8], sig: &[u8], signers: &str, scratch: &Path) -> Result<(), Fail> {
    let (keys, sig_file) = (scratch.join("signers"), scratch.join("signature"));
    std::fs::write(&keys, signers)?;
    std::fs::write(&sig_file, sig)?;
    let mut child = Command::new("ssh-keygen")
        .args(["-Y", "verify", "-n", "kvarts-release", "-I", "kvarts-release", "-f"])
        .arg(&keys)
        .arg("-s")
        .arg(&sig_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Fail::new("packages", format!("ssh-keygen (package openssh): {e}")))?;
    // a refused signature closes the pipe early: the exit status says it
    let _ = child.stdin.take().map(|mut i| i.write_all(text));
    if child.wait()?.success() { Ok(()) } else { Err(Fail::new("signature", "the release is not signed by a key of Kvarts")) }
}

/// The text of a verified description, which must be about the version that was asked for: an old one, signed as well,
/// could have been put in its place.
fn read(text: &[u8], version: &str) -> Result<Description, Fail> {
    let bad = |why: String| Fail::new("format", why);
    let table: toml::Table = toml::from_str(&String::from_utf8_lossy(text)).map_err(|e| bad(e.to_string()))?;
    if table.get("format").and_then(|f| f.as_integer()) != Some(1) {
        return Err(bad(format!("Kvarts {version} is described in a way this version cannot read; install it with install.sh")));
    }
    let d: Description = table.try_into().map_err(|e| bad(e.to_string()))?;
    if d.version != version {
        return Err(Fail::new("signature", format!("the description is of {} and not of {version}", d.version)));
    }
    if d.arch != std::env::consts::ARCH {
        return Err(bad(format!("Kvarts {version} is for {}", d.arch)));
    }
    if d.file != format!("kvarts-{version}-{}.tar.zst", d.arch) {
        return Err(bad(format!("an unexpected archive: {}", d.file)));
    }
    Ok(d)
}

pub fn archive(d: &Description, to: &Path, stop: impl Fn() -> bool, tick: impl FnMut(u64)) -> Result<(), Fail> {
    Ok(net::download(&url(&d.version, &d.file), &d.sha256, d.size, to, stop, tick)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(tag: &str, signed: bool) -> Listed {
        let v = tag.trim_start_matches('v');
        let mut assets = vec![Asset { name: format!("kvarts-{v}.toml") }];
        if signed {
            assets.push(Asset { name: format!("kvarts-{v}.toml.sig") });
        }
        Listed { tag_name: tag.into(), draft: false, assets }
    }

    #[test]
    fn only_newer_signed_versions_are_offered() {
        let v = |s: &str| Version::parse(s).unwrap();
        let list = [listed("v0.1.0", true), listed("v0.3.0", true), listed("v0.10.0-beta.1", true), listed("v0.4.0", false), listed("nightly", true)];
        let found = |own: &str, early: bool| newest(&list, v(own), early).map(|f| f.1);
        assert_eq!(found("0.2.0", false).as_deref(), Some("0.3.0"));
        assert_eq!(found("0.2.0", true).as_deref(), Some("0.10.0-beta.1"));
        assert_eq!(found("0.3.0", false), None);
        assert_eq!(found("0.10.0", true), None);
    }

    const TEXT: &str = "format = 1\nversion = \"0.3.0\"\ncommit = \"c\"\ndate = \"2027-01-01\"\narch = \"x86_64\"\n\
        file = \"kvarts-0.3.0-x86_64.tar.zst\"\nsize = 5\nsha256 = \"00\"\nnotes_en = '''\n- \"New\"\n'''\n";

    #[test]
    fn a_description_is_of_the_version_asked_for() {
        assert_eq!(read(TEXT.as_bytes(), "0.3.0").unwrap().notes_en, "- \"New\"\n");
        assert_eq!(read(TEXT.as_bytes(), "0.4.0").unwrap_err().code, "signature");
        for (from, to) in [("format = 1", "format = 2"), ("x86_64\"\n", "arm\"\n"), ("kvarts-0.3.0-", "../kvarts-"), ("size = 5", "")] {
            assert_eq!(read(TEXT.replacen(from, to, 1).as_bytes(), "0.3.0").unwrap_err().code, "format", "{from}");
        }
    }

    /// install.sh has no repository beside it when curl starts it
    #[test]
    fn the_installer_trusts_the_same_keys() {
        assert!(include_str!("../../../install.sh").contains(&format!("<<'END'\n{}\nEND\n", SIGNERS.trim_end())));
    }

    /// a published build holds only what session/parts.sh lists, so the installer may read nothing else beside itself
    #[test]
    fn a_release_holds_all_that_is_installed_from_it() {
        let parts = include_str!("../../../session/parts.sh");
        let tree: Vec<&str> = parts.split_once("\ntree=(").unwrap().1.split_once(')').unwrap().0.split_whitespace().collect();
        let install = include_str!("../../../session/install.sh").replace("\"$ROOT\"", "$ROOT");
        for rest in install.split("$ROOT/").skip(1) {
            let name = rest.split(|c: char| !(c.is_ascii_alphanumeric() || "._-".contains(c))).next().unwrap();
            // "$ROOT/$p" has no name of its own; fill_tree makes bin and release.toml; target is only in the repository
            assert!(["", "bin", "release.toml", "target"].contains(&name) || tree.contains(&name), "{name} is not in the tree of session/parts.sh");
        }
    }

    #[test]
    fn only_our_signature_is_accepted() {
        let d = std::env::temp_dir().join(format!("kvarts-update-sig-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let sign = |key: &str, ns: &str| {
            let (k, t) = (d.join(key), d.join("text"));
            if !k.exists() {
                assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", "", "-f"]).arg(&k).status().unwrap().success());
            }
            std::fs::write(&t, TEXT).unwrap();
            let _ = std::fs::remove_file(d.join("text.sig"));
            assert!(Command::new("ssh-keygen").args(["-q", "-Y", "sign", "-n", ns, "-f"]).arg(&k).arg(&t).status().unwrap().success());
            std::fs::read(d.join("text.sig")).unwrap()
        };
        let good = sign("ours", "kvarts-release");
        let public = std::fs::read_to_string(d.join("ours.pub")).unwrap();
        let signers = format!("kvarts-release namespaces=\"kvarts-release\" {public}");
        assert_eq!(verify(TEXT.as_bytes(), &good, &signers, &d), Ok(()));
        assert_eq!(verify(b"another text", &good, &signers, &d).unwrap_err().code, "signature");
        assert_eq!(verify(TEXT.as_bytes(), &sign("theirs", "kvarts-release"), &signers, &d).unwrap_err().code, "signature");
        assert_eq!(verify(TEXT.as_bytes(), &sign("ours", "file"), &signers, &d).unwrap_err().code, "signature");
        assert_eq!(verify(TEXT.as_bytes(), &good, SIGNERS, &d).unwrap_err().code, "signature");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
