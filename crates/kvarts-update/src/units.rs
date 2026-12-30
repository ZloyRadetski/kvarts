//! The services of the running session: did they survive the update?

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    running: bool,
    failed: bool,
    restarts: u64,
}

pub type Units = BTreeMap<String, Unit>;

fn systemctl(args: &[&str]) -> String {
    let out = Command::new("systemctl").arg("--user").args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

pub fn active(unit: &str) -> bool {
    systemctl(&["is-active", unit]).trim() == "active"
}

/// Which start of KWin this is; empty outside a session of Kvarts.
pub fn kwin() -> String {
    if active("kvarts-kwin.service") { systemctl(&["show", "-p", "InvocationID", "--value", "kvarts-kwin.service"]).trim().into() } else { String::new() }
}

pub fn stop(unit: &str) {
    systemctl(&["stop", unit]);
}

pub fn start(unit: &str) {
    systemctl(&["start", unit]);
}

fn parse(show: &str) -> Units {
    show.split("\n\n")
        .filter_map(|block| {
            let get = |k: &str| block.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('='));
            let unit = Unit {
                running: get("ActiveState") == Some("active") && get("SubState") == Some("running"),
                failed: get("ActiveState") == Some("failed"),
                restarts: get("NRestarts")?.parse().ok()?,
            };
            Some((get("Id")?.to_string(), unit))
        })
        .filter(|(id, _)| !id.starts_with("kvarts-update"))
        .collect()
}

fn now() -> Units {
    parse(&systemctl(&["show", "kvarts-*.service", "-p", "Id", "-p", "ActiveState", "-p", "SubState", "-p", "NRestarts"]))
}

/// The services that run now.
pub fn running() -> Vec<String> {
    now().into_iter().filter(|(_, u)| u.running).map(|(id, _)| id).collect()
}

/// Of `ids`, those that the build in `tree` still has.
pub fn known(ids: Vec<String>, tree: &Path) -> Vec<String> {
    let file = |id: &str| id.split_once('@').map_or(id.to_string(), |(name, _)| format!("{name}@.service"));
    ids.into_iter().filter(|id| tree.join("session/systemd").join(file(id)).is_file()).collect()
}

/// a service that crashed so often is not going to stay; the shell gives a slot up after four times
const CRASHES: u64 = 3;

#[derive(Debug, PartialEq)]
enum Verdict {
    /// all run, and none was restarted since the last look
    Quiet,
    Waiting,
    Broken(String),
}

fn look(ids: &[String], first: &Units, last: &Units, now: &Units) -> Verdict {
    let mut quiet = true;
    for id in ids {
        let count = |u: &Units| u.get(id).map_or(0, |u| u.restarts);
        match now.get(id) {
            Some(u) if u.failed || u.restarts >= count(first) + CRASHES => return Verdict::Broken(id.clone()),
            Some(u) if u.running && u.restarts == count(last) => {}
            _ => quiet = false,
        }
    }
    if quiet { Verdict::Quiet } else { Verdict::Waiting }
}

/// Waits until all of `ids` run and stay so for a while. The error names the services that do not.
pub fn healthy(ids: &[String]) -> Result<(), String> {
    let (within, steady) = (Duration::from_secs(45), Duration::from_secs(8));
    let start = Instant::now();
    let first = now();
    let (mut last, mut since) = (first.clone(), start);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let units = now();
        match look(ids, &first, &last, &units) {
            Verdict::Broken(id) => return Err(id),
            Verdict::Quiet if since.elapsed() >= steady => return Ok(()),
            Verdict::Quiet => {}
            Verdict::Waiting => since = Instant::now(),
        }
        if start.elapsed() > within {
            let down: Vec<&str> = ids.iter().filter(|i| units.get(*i).is_none_or(|u| !u.running)).map(String::as_str).collect();
            return Err(if down.is_empty() { "services that keep restarting".into() } else { down.join(", ") });
        }
        last = units;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(id: &str, active: &str, sub: &str, n: u32) -> String {
        format!("NRestarts={n}\nId={id}\nActiveState={active}\nSubState={sub}\n")
    }

    #[test]
    fn a_crashing_service_is_noticed() {
        let ids = ["kvarts-wmd.service".to_string(), "kvarts-slot@panel.service".to_string()];
        let at = |active: &str, sub: &str, n| parse(&[show(&ids[0], "active", "running", 0), show(&ids[1], active, sub, n), show("kvarts-update-work.service", "active", "running", 0)].join("\n"));
        let good = at("active", "running", 0);
        assert_eq!(good.len(), 2);
        assert_eq!(look(&ids, &good, &good, &good), Verdict::Quiet);
        let one = at("active", "running", 1);
        assert_eq!(look(&ids, &good, &good, &one), Verdict::Waiting);
        assert_eq!(look(&ids, &good, &one, &one), Verdict::Quiet);
        assert_eq!(look(&ids, &good, &good, &at("activating", "auto-restart", 1)), Verdict::Waiting);
        assert_eq!(look(&ids, &good, &one, &at("active", "running", 3)), Verdict::Broken(ids[1].clone()));
        assert_eq!(look(&ids, &good, &good, &at("failed", "failed", 0)), Verdict::Broken(ids[1].clone()));
        assert_eq!(look(&ids, &good, &good, &Units::new()), Verdict::Waiting);
    }

    #[test]
    fn a_service_that_the_new_build_dropped_is_not_missed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ids = ["kvarts-wmd.service", "kvarts-slot@panel.service", "kvarts-gone.service"].map(String::from);
        assert_eq!(known(ids.to_vec(), &root), ids[..2]);
    }
}
