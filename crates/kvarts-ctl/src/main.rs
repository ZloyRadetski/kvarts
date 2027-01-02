//! kvarts-ctl — the command line of the Kvarts shell.
//!
//!   kvarts-ctl launcher [toggle|open|close]   the launcher (bind it to a key; it replaces `quickshell ipc call ui launcher`)
//!   kvarts-ctl session-menu [toggle|open|close]   lock, sleep, log out, restart, shut down
//!   kvarts-ctl clipboard [toggle|open|close]      the clipboard history (Super+V)
//!   kvarts-ctl popup NAME [toggle|open|close]    any popup slot of slots.toml (the three above are shortcuts for it)
//!   kvarts-ctl slot-failed SLOT               run by systemd (`OnFailure=`) when a slot could not be kept running
//!   kvarts-ctl wait-desktop                   returns when the wallpaper and the panel are up (kvarts-desktop-ready.service)
//!   kvarts-ctl icon [--stamp] NAME…           where the icon of each name is (NAME<TAB>PATH lines; --stamp: <TAB>STAMP too,
//!                                             another one when the picture at PATH is another; app:ID: an application's)
//!   kvarts-ctl zones NAME…                    seconds east of UTC of each time zone now (NAME<TAB>SECONDS lines)
//!   kvarts-ctl proxy status|on|off|check|install-shell|profile NAME|exec CMD…     the system proxy (kvarts-netd)
mod icons;
mod pkg;
mod rice;
mod zones;
use kvarts_proto::{BtCommand, BtEvent, ConfigCommand, ConfigEvent, NetCommand, NetEvent, ShellCommand, ShellEvent};
use std::time::Duration;

const USAGE: &str = "usage: kvarts-ctl launcher [toggle|open|close]
       kvarts-ctl session-menu [toggle|open|close]
       kvarts-ctl clipboard [toggle|open|close]
       kvarts-ctl popup NAME [toggle|open|close]   any popup of slots.toml (launcher, session_menu, clipboard …)
       kvarts-ctl slot-failed SLOT
       kvarts-ctl wait-desktop             wait until the wallpaper and the panel are up (10 s at most)
       kvarts-ctl terminal                 open the terminal chosen in Settings
       kvarts-ctl icon [--stamp] NAME…     path of the icon of each name, read from disk afresh (Qt's cache goes stale)
       kvarts-ctl zones NAME…|--list       offset from UTC (seconds) of each time zone, or of all of them
       kvarts-ctl widget check DIR         what is wrong in a widget package, with file and line
       kvarts-ctl ext list|enable ID|disable ID|off|on|check DIR   manage standalone user extensions
       kvarts-ctl pick-file [KIND] [--multiple] [--title T] [--start DIR] [--name NAME]   open the file chooser (KIND: file|image|video|audio|media|archive|folder|save)
       kvarts-ctl files [--select] [PATH…]  open the file manager at PATH (or Home)
       kvarts-ctl shelf [toggle|open|close] show or hide the shelf
       kvarts-ctl shelf add PATH|TEXT…     put files, a link or a text on the shelf
       kvarts-ctl bluetooth status|on|off|scan
       kvarts-ctl bluetooth connect|disconnect|forget ADDRESS
       kvarts-ctl proxy status            mode, server and the last check
       kvarts-ctl proxy on|off            switch the system proxy (profile setting proxy.mode)
       kvarts-ctl proxy check             connect through the proxy (an IP check_url also prints the address)
       kvarts-ctl proxy install-shell     make open terminals follow the proxy (bash, zsh, fish)
       kvarts-ctl proxy profile NAME      switch to a profile (created if new): each has its own proxy
       kvarts-ctl proxy exec CMD [ARG…]   run a command with the proxy environment
       kvarts-ctl rice list|new|save|pack|use|install|update|rollback|remove|check   whole looks, one folder each
       kvarts-ctl pkg list|install|update|rollback|catalog   manage git packages & catalog (packages.lock)
       kvarts-ctl pkg where KIND ID       folder of a package (KIND: decorations, switchers, …), also one from a rice
       kvarts-ctl profile export|import   export or import a profile with its packages.lock";

/// 0 = nothing to say, 1 = problems (printed one per line)
fn widget_check(dir: &str) -> i32 {
    let found = kvarts_config::check::widget(std::path::Path::new(dir));
    for f in &found {
        println!("{f}");
    }
    if found.is_empty() {
        println!("{dir}: ok");
    }
    i32::from(!found.is_empty())
}

fn ext(args: &[&str]) -> i32 {
    let set_config = |key: &str, value: serde_json::Value| -> bool {
        let mut seen = 0;
        let ok = kvarts_ipc::blocking::call::<_, ConfigEvent, ()>(
            "config",
            &ConfigCommand::Set { key: key.into(), value: value.clone(), screen: None },
            Duration::from_millis(800),
            |_| {
                seen += 1;
                (seen == 2).then_some(())
            },
        )
        .is_some();
        if ok || seen > 0 {
            return true;
        }
        // configd not running: fall back to writing the profile store directly
        let mut st = kvarts_config::Store::load();
        st.set(key, &value);
        st.save().is_ok()
    };
    let read_enabled = || -> Vec<String> {
        let st = kvarts_config::Store::load();
        st.get("extensions.enabled")
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default()
    };
    match args {
        ["list"] => {
            let enabled = read_enabled();
            let list = kvarts_config::packages::list("extensions");
            if list.is_empty() {
                println!("No extensions installed.");
            }
            for (id, dir, _) in list {
                let m = kvarts_config::manifest::Manifest::read(&dir).unwrap_or_default();
                let dis = kvarts_config::disabled::get("extension", &id);
                let state = if let Some(why) = dis {
                    format!("disabled ({why})")
                } else if enabled.iter().any(|x| x == &id) {
                    "enabled".into()
                } else {
                    "off".into()
                };
                let gpu = if m.gpu { " [gpu]" } else { "" };
                println!("{id}\t{state}{gpu}\t{}", m.name.get("en"));
            }
            0
        }
        ["enable", id] => {
            let _ = kvarts_config::disabled::enable("extension", id);
            let mut list = read_enabled();
            if !list.iter().any(|x| x == id) {
                list.push((*id).to_string());
            }
            if set_config("extensions.enabled", serde_json::json!(list)) {
                println!("Enabled extension {id}");
                0
            } else {
                eprintln!("kvarts-ctl ext: could not save extensions.enabled");
                1
            }
        }
        ["disable", id] => {
            let mut list = read_enabled();
            list.retain(|x| x != id);
            if set_config("extensions.enabled", serde_json::json!(list)) {
                println!("Disabled extension {id}");
                0
            } else {
                eprintln!("kvarts-ctl ext: could not save extensions.enabled");
                1
            }
        }
        ["off"] => {
            // emergency stop: pause all extensions immediately via safe_mode and stop running systemd units
            let _ = set_config("extensions.safe_mode", serde_json::json!(true));
            let _ = std::process::Command::new("systemctl").args(["--user", "stop", "kvarts-ext@*.service", "kvarts-ext-gpu@*.service"]).status();
            println!("Safe mode on: all extensions stopped.");
            0
        }
        ["on"] => {
            let _ = set_config("extensions.safe_mode", serde_json::json!(false));
            println!("Safe mode off: enabled extensions will start.");
            0
        }
        ["check", dir] => {
            let found = kvarts_config::check::extension(std::path::Path::new(dir));
            for f in &found {
                println!("{f}");
            }
            if found.is_empty() {
                println!("{dir}: ok");
            }
            i32::from(!found.is_empty())
        }
        _ => {
            eprintln!("usage: kvarts-ctl ext list | enable <id> | disable <id> | off | on | check <dir>");
            2
        }
    }
}

/// `[toggle|open|close]` of a popup; anything else is a usage error
fn popup(name: &str, action: &[&str]) -> ShellCommand {
    let popup = name.to_string();
    match action {
        [] | ["toggle"] => ShellCommand::Toggle { popup },
        ["open"] => ShellCommand::Set { popup, open: true },
        ["close"] => ShellCommand::Set { popup, open: false },
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// 0 = the wallpaper and the panel are up, 1 = not within 10 seconds
fn wait_desktop() -> i32 {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < end {
        // the daemon may not listen yet
        if let Some(ShellEvent::Snapshot { revealed: true, .. }) = kvarts_ipc::blocking::snapshot("shell", Duration::from_millis(500)) {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    1
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cmd = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["launcher", rest @ ..] => popup("launcher", rest),
        ["session-menu", rest @ ..] => popup("session_menu", rest),
        ["clipboard", rest @ ..] => popup("clipboard", rest),
        ["popup", name, rest @ ..] => popup(name, rest),
        ["power-key"] => {
            let ok = kvarts_ipc::blocking::call("session", &kvarts_proto::SessionCommand::PowerKey, Duration::from_secs(2), |_: kvarts_proto::SessionEvent| Some(())).is_some();
            std::process::exit(i32::from(!ok));
        }
        ["slot-failed", slot] => ShellCommand::SlotFailed { slot: slot.to_string() },
        ["wait-desktop"] => std::process::exit(wait_desktop()),
        ["icon", "--list"] => std::process::exit(icons::list()),
        ["icon", "--stamp", names @ ..] if !names.is_empty() => std::process::exit(icons::run(names, true)),
        ["icon", names @ ..] if !names.is_empty() => std::process::exit(icons::run(names, false)),
        ["zones", "--list"] => std::process::exit(zones::list()),
        ["zones", names @ ..] if !names.is_empty() => std::process::exit(zones::run(names)),
        ["widget", "check", dir] => std::process::exit(widget_check(dir)),
        ["ext", rest @ ..] => std::process::exit(ext(rest)),
        ["pick-file", rest @ ..] => std::process::exit(pick_file(rest)),
        ["files", rest @ ..] => std::process::exit(open_files(rest)),
        ["terminal"] => std::process::exit(open_terminal()),
        ["shelf", rest @ ..] => std::process::exit(shelf(rest)),
        ["proxy", rest @ ..] => std::process::exit(proxy(rest)),
        ["bluetooth", rest @ ..] => std::process::exit(bluetooth(rest)),
        ["rice", rest @ ..] => std::process::exit(rice::run(rest)),
        ["pkg", rest @ ..] => std::process::exit(pkg::pkg(rest)),
        ["profile", rest @ ..] => std::process::exit(pkg::profile(rest)),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    // the first line a client gets is the snapshot; the second, if there is one, is the effect of the command
    let mut seen = 0;
    let reached = kvarts_ipc::blocking::call::<_, ShellEvent, ()>("shell", &cmd, Duration::from_millis(600), |_| {
        seen += 1;
        (seen == 2).then_some(())
    });
    // no second line is fine (nothing changed); no connection at all is not
    if reached.is_none() && seen == 0 {
        eprintln!("kvarts-ctl: kvarts-shelld does not answer on shell.sock");
        std::process::exit(1);
    }
}

// ---- proxy ----------------------------------------------------------------------------------------------------

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// the first line of config.sock: the effective settings
fn config_values() -> Option<serde_json::Value> {
    match kvarts_ipc::blocking::snapshot::<ConfigEvent>("config", Duration::from_secs(2))? {
        ConfigEvent::Snapshot { values, .. } => Some(values),
        ConfigEvent::Preview(_) => None,
    }
}

fn config_send(cmd: &ConfigCommand) -> bool {
    // a client that sends and leaves is enough: configd applies it and publishes the new snapshot
    let mut n = 0;
    kvarts_ipc::blocking::call::<_, ConfigEvent, ()>("config", cmd, Duration::from_millis(800), |e| {
        // a preview of an open Settings window is not the answer
        n += matches!(e, ConfigEvent::Snapshot { .. }) as u32;
        (n == 2).then_some(())
    });
    n > 0
}

fn net_snapshot() -> Option<NetEvent> {
    kvarts_ipc::blocking::snapshot("net", Duration::from_secs(2))
}

fn describe(ev: &NetEvent) -> String {
    let NetEvent::Snapshot { mode, active, summary, last_check, .. } = ev else { return String::new() };
    let mut s = format!("mode: {mode}{}\n", if *active { " (in force)" } else { "" });
    if !summary.is_empty() {
        s += &format!("proxy: {summary}\n");
    }
    match last_check {
        Some(c) if c.ok => s += &format!("last check: ok{}\n", if c.ip.is_empty() { String::new() } else { format!(", address {}", c.ip) }),
        Some(c) => s += &format!("last check: failed: {}\n", c.error),
        None => s += "last check: none\n",
    }
    s
}

/// names of the variables that `proxy.env` removes, and the ones it sets
fn read_env_file() -> Option<(Vec<String>, Vec<(String, String)>)> {
    use std::os::unix::fs::MetadataExt;
    let path = kvarts_ipc::runtime_dir().join("proxy.env");
    // the file sets environment variables of what we start: it must be ours alone, a plain file, not writable by others
    let me = std::fs::metadata("/proc/self").ok()?.uid();
    let m = std::fs::symlink_metadata(&path).ok()?;
    if !m.is_file() || m.uid() != me || m.mode() & 0o022 != 0 {
        eprintln!("kvarts-ctl: {} is not a private file of ours: ignored", path.display());
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let mut unset = vec![];
    let mut set = vec![];
    for l in text.lines() {
        if let Some(r) = l.split_once(" then unset ").map(|x| x.1) {
            unset = r.trim_end_matches("; fi").split_whitespace().map(str::to_string).collect();
        } else if let Some((k, v)) = l.strip_prefix("export ").and_then(|r| r.split_once('=')) {
            set.push((k.to_string(), unquote(v)));
        }
    }
    Some((unset, set))
}

/// `'a'\''b'` -> `a'b` (what netd's shell quoting produces)
fn unquote(v: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('\'') {
            let end = r.find('\'').unwrap_or(r.len());
            out.push_str(&r[..end]);
            rest = r.get(end + 1..).unwrap_or("");
        } else if let Some(r) = rest.strip_prefix("\\'") {
            out.push('\'');
            rest = r;
        } else {
            let c = rest.chars().next().unwrap();
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn proxy(a: &[&str]) -> i32 {
    let down = || {
        eprintln!("kvarts-ctl: kvarts-netd does not answer on net.sock");
        1
    };
    match a {
        ["status"] => match net_snapshot() {
            Some(ev) => {
                print!("{}", describe(&ev));
                0
            }
            None => down(),
        },
        ["check"] => {
            let t0 = now();
            // the snapshot that follows the command carries the new result (`at` is when it was made)
            let r = kvarts_ipc::blocking::call::<_, NetEvent, _>("net", &NetCommand::Check, Duration::from_secs(40), |e| match e {
                NetEvent::Snapshot { last_check: Some(c), .. } if c.at >= t0 => Some(c),
                _ => None,
            });
            match r {
                Some(c) if c.ok => {
                    println!("{}", if c.ip.is_empty() { "proxy works".to_string() } else { c.ip });
                    0
                }
                Some(c) => {
                    println!("{}", c.error);
                    1
                }
                None => {
                    println!("no answer from kvarts-netd");
                    1
                }
            }
        }
        ["install-shell"] => {
            let r = kvarts_ipc::blocking::call::<_, NetEvent, _>("net", &NetCommand::InstallShellIntegration, Duration::from_secs(10), |e| match e {
                NetEvent::ShellIntegration { ok, message } => Some((ok, message)),
                _ => None,
            });
            match r {
                Some((ok, m)) => {
                    println!("{m}");
                    if ok { 0 } else { 1 }
                }
                None => down(),
            }
        }
        ["on"] | ["off"] => {
            let mode = if a[0] == "off" {
                "off"
            } else {
                // a script when only a script is set up, else the manual servers
                let p = config_values().map(|v| v["proxy"].clone()).unwrap_or_default();
                let manual = ["http", "socks", "https"].iter().any(|k| p[k]["host"].as_str().is_some_and(|h| !h.trim().is_empty()));
                if !manual && p["pac_url"].as_str().is_some_and(|u| !u.trim().is_empty()) { "pac" } else { "manual" }
            };
            if config_send(&ConfigCommand::Set { key: "proxy.mode".into(), value: mode.into(), screen: None }) {
                println!("proxy: {mode}");
                0
            } else {
                eprintln!("kvarts-ctl: kvarts-configd does not answer on config.sock");
                1
            }
        }
        ["profile", name] => {
            if config_send(&ConfigCommand::Profile { name: name.to_string(), copy_from: None }) {
                println!("profile: {name}");
                0
            } else {
                eprintln!("kvarts-ctl: kvarts-configd does not answer on config.sock");
                1
            }
        }
        ["exec", cmd, rest @ ..] => {
            use std::os::unix::process::CommandExt;
            let mut c = std::process::Command::new(cmd);
            c.args(rest);
            match read_env_file() {
                Some((unset, set)) => {
                    // as the shells do: the old values go only when they came from Kvarts
                    if std::env::var_os("KVARTS_PROXY").is_some() {
                        for n in unset {
                            c.env_remove(n);
                        }
                    }
                    c.envs(set);
                }
                None => eprintln!("kvarts-ctl: no proxy.env (kvarts-netd is not running?): starting {cmd} without the proxy"),
            }
            eprintln!("kvarts-ctl: {cmd}: {}", c.exec());
            127
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

/// Bluetooth through kvarts-netd; a pairing that needs an answer is asked for in the taskbar's menu
fn bluetooth(args: &[&str]) -> i32 {
    let send = |cmd: BtCommand, about: &str, timeout: u64| {
        let done = kvarts_ipc::blocking::call::<_, BtEvent, _>("bt", &cmd, Duration::from_secs(timeout), |e| match e {
            BtEvent::Done { address, ok, error } if address.eq_ignore_ascii_case(about) => Some((ok, error)),
            _ => None,
        });
        match done {
            Some((true, _)) => 0,
            Some((false, e)) => {
                eprintln!("kvarts-ctl: {e}");
                1
            }
            None => {
                eprintln!("kvarts-ctl: no answer from kvarts-netd");
                1
            }
        }
    };
    match args {
        ["status"] => match kvarts_ipc::blocking::snapshot::<BtEvent>("bt", Duration::from_secs(2)) {
            Some(BtEvent::Snapshot { state }) => {
                println!("adapter: {}", if !state.available { "none" } else if state.powered { "on" } else { "off" });
                for d in state.devices {
                    let what = if d.connected { "connected" } else if d.paired { "paired" } else { "seen" };
                    println!("{} {what} {}{}", d.address, d.name, d.battery.map(|b| format!(" ({b}%)")).unwrap_or_default());
                }
                0
            }
            _ => {
                eprintln!("kvarts-ctl: no answer from kvarts-netd");
                1
            }
        },
        ["on"] => send(BtCommand::Power { on: true }, "", 15),
        ["off"] => send(BtCommand::Power { on: false }, "", 15),
        // stays until there is something to choose from
        ["scan"] => {
            let r = send(BtCommand::Scan { on: true }, "", 15);
            if r == 0 {
                std::thread::sleep(Duration::from_secs(8));
            }
            r
        }
        ["connect", a] => send(BtCommand::Connect { address: a.to_string() }, a, 90),
        ["disconnect", a] => send(BtCommand::Disconnect { address: a.to_string() }, a, 20),
        ["forget", a] => send(BtCommand::Forget { address: a.to_string() }, a, 20),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

fn pick_file(args: &[&str]) -> i32 {
    let mut req = kvarts_dialog::DialogRequest { preset: "file".into(), ..Default::default() };
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "file" | "image" | "video" | "audio" | "media" | "archive" => req.preset = args[i].into(),
            "folder" => {
                req.mode = kvarts_proto::FileMode::Folder;
                req.preset = "folder".into();
            }
            "save" => req.mode = kvarts_proto::FileMode::Save,
            "--multiple" | "-m" => req.multiple = true,
            "--title" if i + 1 < args.len() => {
                i += 1;
                req.title = args[i].into();
            }
            "--start" if i + 1 < args.len() => {
                i += 1;
                req.start = std::path::PathBuf::from(args[i]);
            }
            "--name" if i + 1 < args.len() => {
                i += 1;
                req.current_name = args[i].into();
            }
            _ => {
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    match kvarts_dialog::pick(req) {
        kvarts_dialog::DialogOutcome::Accepted(paths) => {
            for p in paths {
                println!("{}", p.display());
            }
            0
        }
        kvarts_dialog::DialogOutcome::Canceled => 1,
        kvarts_dialog::DialogOutcome::Unavailable => {
            eprintln!("kvarts-ctl: kvarts-filed or file-picker slot is not running");
            3
        }
    }
}

/// the terminal chosen in Settings (else an installed one), in the home folder
fn open_terminal() -> i32 {
    use std::os::unix::process::CommandExt;
    let Some(program) = kvarts_config::desktop::terminal_program(&kvarts_config::desktop::applications("")) else {
        eprintln!("kvarts-ctl: no terminal is installed");
        return 1;
    };
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/".into());
    let e = std::process::Command::new(&program).current_dir(home).exec();     // returns only when it failed
    eprintln!("kvarts-ctl: {program}: {e}");
    1
}

fn open_files(args: &[&str]) -> i32 {
    let mut select = false;
    let mut paths: Vec<String> = Vec::new();
    let cwd = std::env::current_dir().ok();
    for &arg in args {
        if arg == "--select" || arg == "-s" {
            select = true;
            continue;
        }
        let cleaned = arg.strip_prefix("file://").unwrap_or(arg);
        let p = std::path::PathBuf::from(cleaned);
        let resolved = if p.is_absolute() || cleaned.starts_with('~') {
            p
        } else if let Some(c) = &cwd {
            c.join(p)
        } else {
            p
        };
        paths.push(resolved.display().to_string());
    }
    files_send(&kvarts_proto::FileCommand::OpenManager { paths, select })
}

fn shelf(args: &[&str]) -> i32 {
    use kvarts_proto::FileCommand;
    let show = |open| FileCommand::ShelfShow { open, x: 0.0, y: 0.0, output: String::new() };
    let cmd = match args {
        [] | ["toggle"] => show(None),
        ["open"] => show(Some(true)),
        ["close"] => show(Some(false)),
        ["add", what @ ..] if !what.is_empty() => {
            // files go together, whatever is no file is a text or a link of its own
            let mut paths = Vec::new();
            for w in what {
                match kvarts_proto::uri::local(w).or_else(|| std::fs::canonicalize(w).ok()) {
                    Some(p) => paths.push(p.display().to_string()),
                    None => {
                        let code = files_send(&FileCommand::ShelfAdd { paths: vec![], text: w.to_string(), show: true });
                        if code != 0 {
                            return code;
                        }
                    }
                }
            }
            if paths.is_empty() {
                return 0;
            }
            FileCommand::ShelfAdd { paths, text: String::new(), show: true }
        }
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    files_send(&cmd)
}

fn files_send(cmd: &kvarts_proto::FileCommand) -> i32 {
    let mut seen = 0;
    kvarts_ipc::blocking::call::<_, kvarts_proto::FileEvent, ()>("files", cmd, Duration::from_millis(600), |_| {
        seen += 1;
        (seen >= 1).then_some(())
    });
    if seen == 0 {
        eprintln!("kvarts-ctl: kvarts-filed does not answer on files.sock");
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_round_trips() {
        assert_eq!(unquote("'http://u:p%40x@h:1'"), "http://u:p%40x@h:1");
        assert_eq!(unquote("'a'\\''b'"), "a'b");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use kvarts_proto::ProxyCheck;
    use std::collections::BTreeMap;

    fn snap(mode: &str, active: bool, summary: &str, last: Option<ProxyCheck>) -> NetEvent {
        NetEvent::Snapshot { mode: mode.into(), active, summary: summary.into(), last_check: last, env: BTreeMap::new() }
    }

    #[test]
    fn popup_maps_actions() {
        assert_eq!(popup("launcher", &[]), ShellCommand::Toggle { popup: "launcher".into() });
        assert_eq!(popup("launcher", &["toggle"]), ShellCommand::Toggle { popup: "launcher".into() });
        assert_eq!(popup("clipboard", &["open"]), ShellCommand::Set { popup: "clipboard".into(), open: true });
        assert_eq!(popup("session_menu", &["close"]), ShellCommand::Set { popup: "session_menu".into(), open: false });
    }

    #[test]
    fn describe_off_without_check() {
        assert_eq!(describe(&snap("off", false, "", None)), "mode: off\nlast check: none\n");
    }

    #[test]
    fn describe_active_with_summary() {
        let s = describe(&snap("manual", true, "10.0.0.1:8080", None));
        assert_eq!(s, "mode: manual (in force)\nproxy: 10.0.0.1:8080\nlast check: none\n");
    }

    #[test]
    fn describe_check_results() {
        let ok = ProxyCheck { ok: true, ip: "1.2.3.4".into(), error: String::new(), at: 1 };
        assert!(describe(&snap("pac", true, "", Some(ok))).ends_with("last check: ok, address 1.2.3.4\n"));
        let ok_noip = ProxyCheck { ok: true, ip: String::new(), error: String::new(), at: 1 };
        assert!(describe(&snap("pac", true, "", Some(ok_noip))).ends_with("last check: ok\n"));
        let bad = ProxyCheck { ok: false, ip: String::new(), error: "timeout".into(), at: 1 };
        assert!(describe(&snap("manual", false, "h:1", Some(bad))).ends_with("last check: failed: timeout\n"));
    }

    #[test]
    fn describe_other_events_is_empty() {
        assert_eq!(describe(&NetEvent::ShellIntegration { ok: true, message: "x".into() }), "");
    }

    #[test]
    fn unquote_plain_and_empty() {
        assert_eq!(unquote(""), "");
        assert_eq!(unquote("plain"), "plain");
        assert_eq!(unquote("''"), "");
        assert_eq!(unquote("'a b'"), "a b");
    }

    #[test]
    fn unquote_mixed_pieces() {
        assert_eq!(unquote("'a'\\''b'\\''c'"), "a'b'c");
        assert_eq!(unquote("'a'b"), "ab");
        assert_eq!(unquote("\\'"), "'");
        assert_eq!(unquote("'ж ю'"), "ж ю");
    }

    #[test]
    fn unquote_unterminated_does_not_panic() {
        assert_eq!(unquote("'abc"), "abc");
        assert_eq!(unquote("'"), "");
        assert_eq!(unquote("'a'\\"), "a\\");
    }

    #[test]
    fn unquote_keeps_shell_metacharacters_literal() {
        assert_eq!(unquote("'$(rm -rf /); `x` \"y\"'"), "$(rm -rf /); `x` \"y\"");
    }

    #[test]
    fn usage_mentions_every_command() {
        for w in ["launcher", "session-menu", "clipboard", "popup", "slot-failed", "icon", "bluetooth", "proxy", "widget check"] {
            assert!(USAGE.contains(w), "{w}");
        }
    }
}
