//! The packages of the system that Kvarts needs (packaging/arch/packages.sh). pacman installs them, after the password.

use crate::Fail;
use kvarts_config::admin::{self, Outcome};
use kvarts_config::release::Release;
use std::path::Path;
use std::process::Command;

/// What the installed version needs and the computer lacks. A Kvarts from pacman has its packages from there.
pub fn missing() -> Vec<String> {
    if Release::installed().is_some_and(|r| r.how == "pacman") { vec![] } else { lacks(&kvarts_config::packages::data_home().join("kvarts/packages.sh")) }
}

/// The same for the unpacked build in `tree`.
pub fn missing_for(tree: &Path) -> Vec<String> {
    lacks(&tree.join("packaging/arch/packages.sh"))
}

fn lacks(list: &Path) -> Vec<String> {
    // pacman -T also knows what stands in for a package, and which version is enough
    let ask = "set -e; . \"$1\"; command -v pacman >/dev/null; mapfile -t all < <(wants); pacman -T \"${all[@]}\" || true";
    let out = if list.is_file() { Command::new("bash").args(["-c", ask, "bash"]).arg(list).output().ok() } else { None };
    out.map(|o| names(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// They become arguments of a command that runs as root: nothing but names gets through.
fn names(text: &str) -> Vec<String> {
    let name = |w: &&str| w.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c));
    text.split_whitespace().filter(name).map(String::from).collect()
}

/// Installs them from the repositories as this computer knows them. Never with -y: a new list of packages without an
/// update of the whole system breaks Arch.
pub fn install(names: &[String]) -> Result<(), Fail> {
    if Path::new("/var/lib/pacman/db.lck").exists() {
        return Err(Fail::new("locked", ""));
    }
    let args: Vec<&str> = ["-S", "--needed", "--noconfirm", "--"].into_iter().chain(names.iter().map(String::as_str)).collect();
    match admin::run("/usr/bin/pacman", &args) {
        Outcome::Done => Ok(()),
        Outcome::Refused => Err(Fail::new("refused", "")),
        Outcome::Failed(said) => Err(Fail::new("packages", said)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_reach_the_command() {
        assert_eq!(names("gst-plugin-va 7zip\ngtk4\n--config=/x -U ../a.pkg A;b qt6-base>=6"), ["gst-plugin-va", "7zip", "gtk4"]);
    }

    #[test]
    fn the_list_of_this_build_can_be_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let out = Command::new("bash").args(["-c", ". \"$1\"; wants", "bash"]).arg(root.join("packaging/arch/packages.sh")).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let all = names(&text);
        assert_eq!(all.len(), text.split_whitespace().count());
        assert!(all.iter().any(|n| n == "gst-plugin-va") && all.iter().any(|n| n == "gcc"));
        assert!(!all.iter().any(|n| n == "rust"), "only a build needs it");
    }
}
