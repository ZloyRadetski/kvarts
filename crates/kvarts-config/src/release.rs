//! What is installed: `release.toml`, written by session/parts.sh, and the order of the versions.

use std::cmp::Ordering;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub date: String,
    /// source (built here from a copy of the repository), release (a published build), pacman
    #[serde(default)]
    pub how: String,
}

impl Release {
    pub fn read(file: &Path) -> Option<Release> {
        toml::from_str(&std::fs::read_to_string(file).ok()?).ok()
    }

    /// The user's own install, then the package of pacman. `None` also after an install that broke off.
    pub fn installed() -> Option<Release> {
        let own = crate::packages::data_home().join("kvarts/release.toml");
        if own.exists() { Release::read(&own) } else { Release::read(Path::new("/usr/share/kvarts/release.toml")) }
    }
}

/// `0.2.0`, or `0.2.0-beta.1` for an early one. An early version comes before the full one it leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version {
    main: [u32; 3],
    early: Option<(Stage, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Stage {
    Alpha,
    Beta,
    Rc,
}

impl Version {
    /// Only the exact form that packaging/release/kvarts-release makes: a version also becomes the name of a folder.
    pub fn parse(s: &str) -> Option<Version> {
        fn number(s: &str) -> Option<u32> {
            (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))).then(|| s.parse().ok())?
        }
        let (main, early) = s.split_once('-').map_or((s, None), |(m, e)| (m, Some(e)));
        let main: Vec<u32> = main.split('.').map(number).collect::<Option<_>>()?;
        let early = match early {
            None => None,
            Some(e) => {
                let (stage, n) = e.split_once('.')?;
                let stage = match stage {
                    "alpha" => Stage::Alpha,
                    "beta" => Stage::Beta,
                    "rc" => Stage::Rc,
                    _ => return None,
                };
                Some((stage, number(n)?))
            }
        };
        Some(Version { main: main.try_into().ok()?, early })
    }

    pub fn is_early(&self) -> bool {
        self.early.is_some()
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Version) -> Ordering {
        self.main.cmp(&o.main).then_with(|| match (self.early, o.early) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => a.cmp(&b),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Version) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let list = ["0.1.0", "0.2.0-alpha.2", "0.2.0-beta.1", "0.2.0-beta.10", "0.2.0-rc.1", "0.2.0", "0.2.1-beta.1", "0.10.0", "1.0.0"];
        let v: Vec<Version> = list.iter().map(|s| Version::parse(s).unwrap()).collect();
        assert!(v.windows(2).all(|w| w[0] < w[1]));
        assert!(v[2].is_early() && !v[5].is_early());
    }

    #[test]
    fn anything_else_is_not_a_version() {
        for s in ["", "0.2", "0.2.0.1", "v0.2.0", "0.2.0-", "0.2.0-beta", "0.2.0-dev.1", "../../x", "0.2.0-beta.1/..", "00.2.0", "+1.0.0", "0.2.0-beta.01"] {
            assert_eq!(Version::parse(s), None, "{s}");
        }
    }
}
