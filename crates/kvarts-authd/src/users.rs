//! Names of the users polkit offers, from the system's user database (`getent` also knows systemd-homed, LDAP …).

#[derive(Debug, Clone, PartialEq)]
pub struct User {
    /// the login name, for the helper
    pub name: String,
    /// what the window shows
    pub label: String,
}

/// (tests only) `name:x:uid:gid:full name,…:home:shell`
#[cfg(test)]
fn parse(line: &str) -> Option<(u32, User)> {
    let mut f = line.split(':');
    let name = f.next()?.to_string();
    let uid = f.nth(1)?.parse().ok()?;
    let full = f.nth(1)?.split(',').next().unwrap_or("").trim();
    let label = if full.is_empty() || full == name { name.clone() } else { format!("{full} ({name})") };
    Some((uid, User { name, label }))
}

/// libc's user database (it knows what nsswitch does: systemd-homed, LDAP …), remembered for a while
fn cached(uid: u32) -> Option<User> {
    use std::{collections::HashMap, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
    static CACHE: OnceLock<Mutex<HashMap<u32, (Instant, User)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some((at, u)) = cache.lock().unwrap().get(&uid) {
        if at.elapsed() < Duration::from_secs(300) {
            return Some(u.clone());
        }
    }
    let user = passwd(uid)?;
    cache.lock().unwrap().insert(uid, (Instant::now(), user.clone()));
    Some(user)
}

fn passwd(uid: u32) -> Option<User> {
    use std::ffi::CStr;
    let mut buf = vec![0u8; 1024];
    loop {
        // SAFETY: zeroed passwd is plain data; getpwuid_r fills it with pointers into `buf`, which outlives the reads below
        let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
        let mut res: *mut libc::passwd = std::ptr::null_mut();
        let rc = unsafe { libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr().cast(), buf.len(), &mut res) };
        if rc == libc::ERANGE && buf.len() < 1 << 20 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if rc != 0 || res.is_null() {
            return None;
        }
        let text = |p: *const libc::c_char| if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() };
        let (name, gecos) = (text(pw.pw_name), text(pw.pw_gecos));
        let full = gecos.split(',').next().unwrap_or("").trim();
        let label = if full.is_empty() || full == name { name.clone() } else { format!("{full} ({name})") };
        return Some(User { name, label });
    }
}

/// in polkit's order, the person at the screen first if they are among them
pub fn lookup(uids: &[u32]) -> Vec<User> {
    use std::os::unix::fs::MetadataExt;
    let me = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let mut uids = uids.to_vec();
    uids.sort_by_key(|u| Some(*u) != me);
    uids.iter()
        .filter_map(|u| {
            cached(*u)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_is_found_through_libc() {
        assert_eq!(cached(0).map(|u| u.name), Some("root".into()));
        assert_eq!(cached(0).map(|u| u.name), Some("root".into()));
    }

    #[test]
    fn passwd_lines() {
        assert_eq!(parse("kv:x:1000:1000:Kv Tester,,,:/home/kv:/bin/bash"), Some((1000, User { name: "kv".into(), label: "Kv Tester (kv)".into() })));
        assert_eq!(parse("root:x:0:0::/root:/bin/bash").unwrap().1.label, "root");
    }

    #[test]
    fn labels_show_the_full_name_only_when_it_adds_something() {
        let l = |line: &str| parse(line).unwrap().1.label;
        assert_eq!(l("ann:x:1001:1001:Ann Lee:/home/ann:/bin/zsh"), "Ann Lee (ann)");
        assert_eq!(l("ann:x:1001:1001:ann,room 1,555:/home/ann:/bin/zsh"), "ann");
        assert_eq!(l("ann:x:1001:1001:  :/home/ann:/bin/zsh"), "ann");
        assert_eq!(l("ann:x:1001:1001:Анна,,,:/home/ann:/bin/zsh"), "Анна (ann)");
    }

    #[test]
    fn broken_passwd_lines_are_none() {
        assert!(parse("").is_none());
        assert!(parse("name").is_none());
        assert!(parse("a:x:notanumber:0::/:/bin/sh").is_none());
        assert!(parse("a:x:1").is_none());
        assert_eq!(parse("a:x:4294967295:0:A:/:/bin/sh").unwrap().0, u32::MAX);
        assert!(parse("a:x:-1:0:A:/:/bin/sh").is_none());
    }

    #[test]
    fn unknown_uids_are_skipped_and_empty_input_is_empty() {
        assert!(lookup(&[]).is_empty());
        assert!(lookup(&[4_000_000_123]).is_empty());
        let r = lookup(&[4_000_000_123, 0]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "root");
    }

    #[test]
    fn the_person_at_the_screen_comes_first() {
        use std::os::unix::fs::MetadataExt;
        let me = std::fs::metadata("/proc/self").unwrap().uid();
        if me == 0 {
            return;
        }
        let Some(mine) = cached(me) else { return };
        let r = lookup(&[0, me]);
        assert_eq!(r[0], mine);
        assert_eq!(r[1].name, "root");
        // the other users keep polkit's order
        let r = lookup(&[me, 0]);
        assert_eq!(r[0], mine);
    }

    #[test]
    fn the_cache_returns_the_same_answer() {
        assert_eq!(cached(0), cached(0));
        assert_eq!(cached(0).unwrap().label.contains("root"), true);
    }
}
