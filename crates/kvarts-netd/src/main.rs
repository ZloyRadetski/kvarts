//! kvarts-netd — the system proxy. The only place that writes proxy state.
//!
//! It follows the settings (`proxy.*` of the active profile, from kvarts-configd on config.sock) and puts them where Linux
//! programs look for a proxy: the session environment (systemd and D-Bus activation, for programs started from now on),
//! `environment.d` (next login), a file the shells source before each prompt, GNOME (dconf), KDE (kioslaverc), and, when asked,
//! git, npm and pip. It also serves the network applet (nm.rs). Everything it writes is remembered in `~/.local/state/kvarts/proxy-applied.toml`, so switching the
//! proxy off removes exactly that. Commands (net.sock): check the proxy, install the shell integration.
mod model;
mod bt;
mod nm;
mod targets;

use anyhow::Result;
use kvarts_proto::{ConfigEvent, NetCommand, NetEvent, ProxyCheck};
use model::{Mode, Proxy};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};
use targets::{Existing, Gsettings, Ini, Record};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::UnixStream,
    sync::{broadcast, mpsc},
};

fn log(m: impl std::fmt::Display) {
    eprintln!("kvarts-netd: {m}");
}

// ---- where things are ---------------------------------------------------------------------------------------

#[derive(Clone)]
struct Paths {
    home: PathBuf,
    /// `$XDG_CONFIG_HOME`
    config: PathBuf,
    /// `$XDG_DATA_HOME`
    data: PathBuf,
    /// `$XDG_STATE_HOME/kvarts/proxy-applied.toml`
    record: PathBuf,
    /// `$XDG_RUNTIME_DIR/kvarts`
    runtime: PathBuf,
    /// write GNOME's settings (off in the tests: they must never touch the real dconf)
    gnome: bool,
}

impl Paths {
    fn from_env() -> Paths {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let dir = |var: &str, rel: &str| std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(rel));
        Paths {
            config: dir("XDG_CONFIG_HOME", ".config"),
            data: dir("XDG_DATA_HOME", ".local/share"),
            record: dir("XDG_STATE_HOME", ".local/state").join("kvarts/proxy-applied.toml"),
            runtime: kvarts_ipc::runtime_dir(),
            gnome: true,
            home,
        }
    }
}

// ---- applying -------------------------------------------------------------------------------------------------

const ENV_D_NAME: &str = "90-kvarts-proxy.conf";
const MARK: &str = "# kvarts-proxy";

fn git_config(p: &Paths) -> PathBuf {
    let xdg = p.config.join("git/config");
    let plain = p.home.join(".gitconfig");
    if !plain.exists() && xdg.exists() { xdg } else { plain }
}

/// is this file written by us (so it may be removed)?
fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|s| s.starts_with("# Written by kvarts-netd"))
}

/// Files and per-program settings. Blocking (it runs `gsettings`, `dconf`).
fn apply_files(proxy: &Proxy, paths: &Paths, rec: &mut Record) -> Vec<String> {
    let mut out = vec![];
    let env = proxy.env();
    // the shells' files: always there, so an open terminal learns about "off" too
    for (name, text) in [("proxy.env", model::render_sh(&env)), ("proxy.fish", model::render_fish(&env))] {
        if let Err(e) = targets::write_private(&paths.runtime.join(name), &text) {
            out.push(format!("{name}: {e}"));
        }
    }
    // the next login
    let envd = paths.config.join("environment.d").join(ENV_D_NAME);
    if proxy.active() {
        if let Err(e) = targets::write_private(&envd, &model::render_environment_d(&env)) {
            out.push(format!("environment.d: {e}"));
        }
    } else if ours(&envd) {
        let _ = std::fs::remove_file(&envd);
    }
    // GNOME: only where the schema exists
    let want: Vec<_> = model::gsettings(proxy);
    let has_entries = rec.entry.iter().any(|e| e.target == "gsettings");
    if paths.gnome && (!want.is_empty() || has_entries) {
        if let Some(mut gs) = Gsettings::open() {
            out.extend(targets::reconcile(&mut gs, rec, "gsettings", &want, Existing::Take));
        }
    }
    // KDE: the file is plain INI
    let kio: Vec<_> = model::kioslaverc(proxy).into_iter().map(|(k, v)| (model::KIO_SECTION.to_string(), k, v)).collect();
    if !kio.is_empty() || rec.entry.iter().any(|e| e.target == "kioslaverc") {
        let mut ini = Ini::open(&paths.config.join("kioslaverc"), "=", "");
        out.extend(targets::reconcile(&mut ini, rec, "kioslaverc", &kio, Existing::Take));
    }
    // the tools that were asked for; a value the user set is not replaced
    let tool = |name: &str, path: PathBuf, sep: &'static str, indent: &'static str, section: &str, keys: Vec<(String, String)>, rec: &mut Record, out: &mut Vec<String>| {
        let want: Vec<_> = keys.into_iter().map(|(k, v)| (section.to_string(), k, v)).collect();
        if !want.is_empty() || rec.entry.iter().any(|e| e.target == name) {
            let mut ini = Ini::open(&path, sep, indent);
            out.extend(targets::reconcile(&mut ini, rec, name, &want, Existing::Leave));
        }
    };
    tool("git", git_config(paths), " = ", "\t", "http", model::git_keys(proxy), rec, &mut out);
    tool("npm", paths.home.join(".npmrc"), "=", "", "", model::npm_keys(proxy), rec, &mut out);
    tool("pip", paths.config.join("pip/pip.conf"), " = ", "", "global", model::pip_keys(proxy), rec, &mut out);
    out
}

/// the session environment: systemd's user manager (everything it starts from now on) and the D-Bus activation
/// environment (services D-Bus starts). Through the buses, not `systemctl set-environment`: the password would show
/// in `ps`.
async fn apply_session_env(proxy: &Proxy, rec: &mut Record) -> Result<()> {
    let conn = zbus::Connection::session().await?;
    let env = proxy.env();
    let set: Vec<String> = env.iter().filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}={v}"))).collect();
    let unset: Vec<String> = env.iter().filter(|(_, v)| v.is_none()).map(|(k, _)| k.clone()).collect();
    if !proxy.active() && !rec.env {
        return Ok(()); // never set by us: not ours to remove
    }
    // D-Bus first: dbus-broker passes an update on to systemd's environment too, so what is done to systemd has to come after.
    // D-Bus cannot remove a variable: an empty one means "no proxy" to every program that reads it.
    let mut dbus: HashMap<String, String> = env.iter().filter_map(|(k, v)| v.as_ref().map(|v| (k.clone(), v.clone()))).collect();
    if rec.env {
        for k in &unset {
            dbus.insert(k.clone(), String::new());
        }
    }
    if !dbus.is_empty() {
        conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "UpdateActivationEnvironment", &(dbus,)).await?;
        // the hand-over to systemd is asynchronous: without the wait it can land after the removal below
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let systemd = |m: &'static str, a: Vec<String>| {
        let conn = conn.clone();
        async move {
            conn.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), m, &(a,)).await
        }
    };
    if !set.is_empty() {
        systemd("SetEnvironment", set.clone()).await?;
    }
    // what we set before and no longer want (the old SOCKS entry when only HTTP is left)
    if !unset.is_empty() && rec.env {
        systemd("UnsetEnvironment", unset.clone()).await?;
    }
    rec.env = proxy.active();
    Ok(())
}

/// KDE programs read kioslaverc once; this tells the running ones to read it again
async fn tell_kde() {
    if let Ok(conn) = zbus::Connection::session().await {
        let _ = conn.emit_signal(None::<&str>, "/KIO/Scheduler", "org.kde.KIO.Scheduler", "reparseSlaveConfiguration", &("",)).await;
    }
}

// ---- terminal integration -----------------------------------------------------------------------------------

const SNIPPETS: [(&str, &str); 3] = [
    ("proxy.bash", include_str!("../../../session/shell/proxy.bash")),
    ("proxy.zsh", include_str!("../../../session/shell/proxy.zsh")),
    ("proxy.fish", include_str!("../../../session/shell/proxy.fish")),
];

/// the line that loads the snippet, marked so it is added once and can be found again
fn source_line(shell: &str) -> String {
    let f = format!("$HOME/.local/share/kvarts/shell/proxy.{shell}");
    match shell {
        "fish" => format!("test -r \"{f}\"; and source \"{f}\" {MARK}"),
        _ => format!("[ -r \"{f}\" ] && . \"{f}\" {MARK}"),
    }
}

/// add `line` to a file unless a line with the mark is already there; true if the file changed
fn add_line(path: &Path, line: &str) -> std::io::Result<bool> {
    // only a missing file is an empty one: what cannot be read must not be written over
    let cur = match std::fs::read_to_string(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        r => r.unwrap_or_default(),
    };
    if cur.lines().any(|l| l.contains(MARK)) {
        return Ok(false);
    }
    let sep = if cur.is_empty() || cur.ends_with('\n') { "" } else { "\n" };
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, format!("{cur}{sep}{line}\n"))?;
    Ok(true)
}

/// the snippets go to `~/.local/share/kvarts/shell/`, one marked line to the rc file of each shell that exists
fn install_shell_integration(paths: &Paths) -> (bool, String) {
    let dir = paths.data.join("kvarts/shell");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return (false, format!("{}: {e}", dir.display()));
    }
    for (name, text) in SNIPPETS {
        if let Err(e) = std::fs::write(dir.join(name), text) {
            return (false, format!("{name}: {e}"));
        }
    }
    let exists = |exe: &str, rc: &Path| targets::which(exe).is_some() || rc.exists();
    let mut done = vec![];
    let mut seen = vec![];
    let jobs: [(&str, PathBuf); 3] = [
        ("bash", paths.home.join(".bashrc")),
        ("zsh", paths.home.join(".zshrc")),
        // fish reads every file of conf.d: ours is a file of its own
        ("fish", paths.config.join("fish/conf.d/kvarts-proxy.fish")),
    ];
    for (shell, rc) in jobs {
        let present = if shell == "fish" { targets::which("fish").is_some() || paths.config.join("fish").exists() } else { exists(shell, &rc) };
        if !present {
            continue;
        }
        seen.push(shell);
        match add_line(&rc, &source_line(shell)) {
            Ok(true) => done.push(shell),
            Ok(false) => {}
            Err(e) => return (false, format!("{}: {e}", rc.display())),
        }
    }
    let msg = match (done.is_empty(), seen.is_empty()) {
        (_, true) => "no bash, zsh or fish found".to_string(),
        (true, _) => format!("already installed ({})", seen.join(", ")),
        _ => format!("installed for {}", done.join(", ")),
    };
    (true, msg)
}

// ---- checking ---------------------------------------------------------------------------------------------------

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// curl's config syntax: a double-quoted string
fn curl_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn web_url(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// one request through `proxy_url` (given on curl's standard input, not on its command line, so the password is not in `ps`)
fn curl_via(url: &str, proxy_url: Option<&str>, secrets: &[&str]) -> Result<String, String> {
    use std::io::Write;
    // only http(s) addresses, on one line: no file:// or other protocols, no extra lines in curl's config
    if !web_url(url) {
        return Err("only http and https addresses are allowed".into());
    }
    let mut cfg = format!("url = {}\nsilent\nshow-error\nfail\nmax-time = 12\nconnect-timeout = 8\nproto = \"=http,https\"\nproto-redir = \"=http,https\"\n", curl_quote(url));
    if let Some(p) = proxy_url {
        cfg.push_str(&format!("proxy = {}\n", curl_quote(p)));
    }
    let mut cmd = Command::new("curl");
    cmd.args(["-q", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for v in model::VARS {
        cmd.env_remove(v);
    }
    let mut ch = cmd.spawn().map_err(|e| format!("curl: {e}"))?;
    ch.stdin.take().unwrap().write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
    let o = ch.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).trim().chars().take(200).collect());
    }
    Err(scrub(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("curl failed"), secrets))
}

/// an error line without any password that may be in it
fn scrub(line: &str, secrets: &[&str]) -> String {
    let mut s = line.trim().to_string();
    for sec in secrets.iter().filter(|s| !s.is_empty()) {
        s = s.replace(sec, "***").replace(&model::pct(sec), "***");
    }
    s.chars().take(160).collect()
}

fn looks_like_ip(s: &str) -> bool {
    !s.is_empty() && s.len() <= 45 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
}

/// A request through the proxy (any answer is a success; an address in it is kept). Several kinds of proxy: the first that works wins.
fn check(proxy: &Proxy) -> ProxyCheck {
    let mut r = ProxyCheck { at: now(), ..Default::default() };
    match proxy.effective() {
        Mode::Off => r.error = "the proxy is off".into(),
        Mode::Pac => match curl_via(&proxy.pac_url, None, &[]) {
            Ok(_) => r.ok = true,
            Err(e) => r.error = format!("PAC: {e}"),
        },
        Mode::Manual => {
            let mut tries: Vec<(String, &model::Endpoint)> = vec![];
            for e in [&proxy.https, &proxy.http].into_iter().flatten().take(1) {
                tries.push((e.url("http"), e));
            }
            if let (Some(u), Some(e)) = (proxy.socks_url(), &proxy.socks) {
                tries.push((u, e));
            }
            let mut errors = vec![];
            for (url, e) in tries {
                match curl_via(&proxy.check_url, Some(&url), &[&e.pass]) {
                    Ok(body) => {
                        r.ok = true;
                        r.ip = if looks_like_ip(&body) { body } else { String::new() };
                        return r;
                    }
                    Err(err) => errors.push(format!("{}: {err}", e.plain())),
                }
            }
            r.error = errors.join("; ");
        }
    }
    r
}

/// is the proxy's port open? (cheap: the periodic test)
async fn reachable(proxy: &Proxy) -> Result<(), String> {
    if proxy.effective() != Mode::Manual {
        return Ok(());
    }
    let mut last = String::new();
    for e in proxy.servers() {
        match tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect(e.hostport())).await {
            Ok(Ok(_)) => return Ok(()),
            Ok(Err(err)) => last = format!("{}: {err}", e.plain()),
            Err(_) => last = format!("{}: timed out", e.plain()),
        }
    }
    Err(last)
}

#[derive(Clone)]
struct HttpResult {
    ok: bool,
    status: u16,
    body: String,
    content_type: String,
    error: String,
}

const HTTP_DEFAULT_MAX_BYTES: usize = 256 * 1024;
const HTTP_HARD_MAX_BYTES: usize = 2 * 1024 * 1024;
const HTTP_CACHE_MAX_ENTRIES: usize = 64;

fn valid_header(name: &str, value: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && value.len() <= 512
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !name.eq_ignore_ascii_case("proxy-authorization")
        && !value.chars().any(|c| c.is_control())
}

fn proxy_for_url(proxy: Option<&Proxy>, url: &str) -> (Option<String>, Vec<String>) {
    let Some(p) = proxy else { return (None, vec![]) };
    if p.effective() != Mode::Manual {
        return (None, vec![]);
    }
    let is_https = url.to_ascii_lowercase().starts_with("https://");
    let ep = if is_https {
        p.https.as_ref().or(p.http.as_ref())
    } else {
        p.http.as_ref().or(p.https.as_ref())
    };
    if let Some(e) = ep {
        return (Some(e.url("http")), if e.pass.is_empty() { vec![] } else { vec![e.pass.clone()] });
    }
    if let (Some(u), Some(e)) = (p.socks_url(), &p.socks) {
        return (Some(u), if e.pass.is_empty() { vec![] } else { vec![e.pass.clone()] });
    }
    (None, vec![])
}

/// Controlled HTTP(S) GET request for packages with `net.internet`: honors the active system proxy,
/// restricts to http/https, limits size and time, and never puts credentials in argv.
fn http_fetch(url: &str, headers: &[(String, String)], max_bytes: usize, proxy: Option<&Proxy>) -> HttpResult {
    use std::io::{Read, Write};
    if !web_url(url) {
        return HttpResult { ok: false, status: 0, body: String::new(), content_type: String::new(), error: "only http and https addresses are allowed".into() };
    }
    let cap = if max_bytes == 0 { HTTP_DEFAULT_MAX_BYTES } else { max_bytes.min(HTTP_HARD_MAX_BYTES) };
    let (proxy_url, secret_owned) = proxy_for_url(proxy, url);
    let secrets: Vec<&str> = secret_owned.iter().map(String::as_str).collect();
    let mut cfg = format!(
        "url = {}\nsilent\nshow-error\nlocation\nmax-redirs = 5\nmax-time = 15\nconnect-timeout = 8\nmax-filesize = {}\nproto = \"=http,https\"\nproto-redir = \"=http,https\"\nwrite-out = \"\\n%{{http_code}}\\n%{{content_type}}\"\n",
        curl_quote(url),
        cap
    );
    if let Some(p) = &proxy_url {
        cfg.push_str(&format!("proxy = {}\n", curl_quote(p)));
    }
    for (k, v) in headers.iter().take(16) {
        if valid_header(k, v) {
            cfg.push_str(&format!("header = {}\n", curl_quote(&format!("{k}: {v}"))));
        }
    }
    let mut cmd = Command::new("curl");
    cmd.args(["-q", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for v in model::VARS {
        cmd.env_remove(v);
    }
    let mut ch = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return HttpResult { ok: false, status: 0, body: String::new(), content_type: String::new(), error: format!("curl: {e}") },
    };
    if let Some(mut stdin) = ch.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }
    let mut raw = Vec::new();
    let limit = (cap + 512) as u64;
    if let Some(stdout) = ch.stdout.take() {
        let _ = stdout.take(limit).read_to_end(&mut raw);
    }
    let mut err_buf = Vec::new();
    if let Some(stderr) = ch.stderr.take() {
        let _ = stderr.take(4096).read_to_end(&mut err_buf);
    }
    let status_ok = ch.wait().map(|s| s.success()).unwrap_or(false);
    if !status_ok {
        let err = scrub(String::from_utf8_lossy(&err_buf).lines().next().unwrap_or("request failed"), &secrets);
        return HttpResult { ok: false, status: 0, body: String::new(), content_type: String::new(), error: err };
    }
    let text = String::from_utf8_lossy(&raw);
    let mut parts = text.rsplitn(3, '\n');
    let content_type = parts.next().unwrap_or("").trim().to_string();
    let code_str = parts.next().unwrap_or("").trim();
    let body_raw = parts.next().unwrap_or("");
    let status = code_str.parse::<u16>().unwrap_or(0);
    let truncated = body_raw.len() > cap;
    let body = if truncated {
        let mut end = cap;
        while end > 0 && !body_raw.is_char_boundary(end) {
            end -= 1;
        }
        body_raw[..end].to_string()
    } else {
        body_raw.to_string()
    };
    let ok = (200..300).contains(&status);
    let error = if ok { String::new() } else { format!("HTTP {status}") };
    HttpResult { ok, status, body, content_type, error }
}

// ---- state ------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct State {
    proxy: Option<Proxy>,
    last_check: Option<ProxyCheck>,
    lang: String,
    /// told the user about the current failure already
    told: bool,
}

struct Core {
    st: Mutex<State>,
    events: broadcast::Sender<NetEvent>,
    paths: Paths,
    bus: tokio::sync::OnceCell<zbus::Connection>,
    /// one apply at a time
    apply: tokio::sync::Mutex<()>,
    /// in-memory GET cache for `NetCommand::HttpFetch`: cache_key → (stored_at, ttl_secs, result)
    http_cache: Mutex<std::collections::HashMap<String, (std::time::Instant, u32, HttpResult)>>,
    /// cap concurrent package HTTP fetches to 4 in flight
    http_sem: Arc<tokio::sync::Semaphore>,
}

impl Core {
    fn snapshot(&self) -> NetEvent {
        let st = self.st.lock().unwrap();
        match &st.proxy {
            Some(p) => NetEvent::Snapshot {
                mode: match p.mode {
                    Mode::Off => "off",
                    Mode::Manual => "manual",
                    Mode::Pac => "pac",
                }
                .into(),
                active: p.active(),
                summary: p.summary(),
                last_check: st.last_check.clone(),
                env: p.env(),
            },
            None => NetEvent::Snapshot { mode: "off".into(), active: false, summary: String::new(), last_check: None, env: Default::default() },
        }
    }

    fn publish(&self) {
        let _ = self.events.send(self.snapshot());
    }

    async fn on_config(self: &Arc<Self>, values: serde_json::Value) {
        let new = Proxy::from_config(&values);
        let lang = values["locale"]["lang"].as_str().map(str::to_string).unwrap_or_default();
        {
            let mut st = self.st.lock().unwrap();
            st.lang = lang;
            if st.proxy.as_ref() == Some(&new) {
                return; // some other setting changed
            }
        }
        self.set_proxy(new).await;
    }

    async fn set_proxy(self: &Arc<Self>, new: Proxy) {
        let applying = self.apply.lock().await;
        let paths = self.paths.clone();
        let p = new.clone();
        let mut rec = Record::load(&paths.record);
        let (mut rec, logs) = tokio::task::spawn_blocking(move || {
            let logs = apply_files(&p, &paths, &mut rec);
            (rec, logs)
        })
        .await
        .unwrap_or_default();
        for l in &logs {
            log(l);
        }
        if let Err(e) = apply_session_env(&new, &mut rec).await {
            log(format!("session environment: {e}"));
        }
        if let Err(e) = rec.save(&self.paths.record) {
            log(format!("record: {e}"));
        }
        tell_kde().await;
        log(format!("applied: {:?} {}", new.effective(), new.summary()));
        {
            let mut st = self.st.lock().unwrap();
            st.proxy = Some(new.clone());
            st.last_check = None;
            st.told = false;
        }
        self.publish();
        // the next change need not wait for a server that does not answer
        drop(applying);
        if new.active() {
            self.reach().await;
        }
    }

    async fn bus(&self) -> Option<&zbus::Connection> {
        self.bus.get_or_try_init(|| zbus::Connection::session()).await.ok()
    }

    /// a notification through kvarts-notifyd (org.freedesktop.Notifications)
    async fn notify(&self, summary: &str, body: &str) {
        let Some(conn) = self.bus().await else { return };
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::from([("urgency", zbus::zvariant::Value::U8(1))]);
        let acts: Vec<String> = vec![];
        for _ in 0..10 {
            let r = conn
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &("Kvarts", 0u32, "network-error", summary, body, &acts, &hints, 10_000i32),
                )
                .await;
            match r {
                Ok(_) => return,
                Err(e) => {
                    log(format!("notify: {e}"));
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }

    /// the proxy failed: tell the user once per failure
    async fn failed(&self, host: &str) {
        let (lang, first) = {
            let mut st = self.st.lock().unwrap();
            let first = !st.told;
            st.told = true;
            (st.lang.clone(), first)
        };
        if first {
            let t = kvarts_config::i18n::catalog(&kvarts_config::i18n::ui_lang(Some(&lang).filter(|l| !l.is_empty()).map(String::as_str)));
            let summary = kvarts_config::i18n::fill(&t.tr("Proxy not reachable: {host}"), &[("host", &host)]);
            self.notify(&summary, &t.tr("Programs that use the proxy will not connect. Check it in Settings → Proxy.")).await;
        }
    }

    /// the cheap, periodic test: is the proxy's port open?
    async fn reach(self: &Arc<Self>) {
        let Some(p) = self.st.lock().unwrap().proxy.clone().filter(Proxy::active) else { return };
        match reachable(&p).await {
            Ok(()) => {
                let mut st = self.st.lock().unwrap();
                st.told = false;
                if st.last_check.as_ref().is_some_and(|c| !c.ok) {
                    st.last_check = Some(ProxyCheck { ok: true, at: now(), ..Default::default() });
                    drop(st);
                    self.publish();
                }
            }
            Err(e) => {
                log(format!("not reachable: {e}"));
                self.st.lock().unwrap().last_check = Some(ProxyCheck { ok: false, ip: String::new(), error: e, at: now() });
                self.publish();
                self.failed(&p.summary()).await;
            }
        }
    }

    async fn handle(self: &Arc<Self>, c: NetCommand) {
        match c {
            NetCommand::Check => {
                let Some(p) = self.st.lock().unwrap().proxy.clone() else { return };
                let r = tokio::task::spawn_blocking({
                    let p = p.clone();
                    move || check(&p)
                })
                .await
                .unwrap_or_default();
                log(format!("check: {}", if r.ok { format!("ok {}", r.ip) } else { r.error.clone() }));
                let ok = r.ok;
                {
                    let mut st = self.st.lock().unwrap();
                    st.last_check = Some(r);
                    if ok {
                        st.told = false;
                    }
                }
                self.publish();
                if !ok && p.active() {
                    self.failed(&p.summary()).await;
                }
            }
            NetCommand::InstallShellIntegration => {
                let paths = self.paths.clone();
                let (ok, message) = tokio::task::spawn_blocking(move || install_shell_integration(&paths)).await.unwrap_or((false, "failed".into()));
                log(format!("shell integration: {message}"));
                let _ = self.events.send(NetEvent::ShellIntegration { ok, message });
            }
            NetCommand::Apply => {
                let p = self.st.lock().unwrap().proxy.take();
                if let Some(p) = p {
                    self.set_proxy(p).await;
                }
            }
            NetCommand::HttpFetch { id, url, headers, cache_secs, max_bytes } => {
                let ttl = cache_secs.min(3600);
                let cache_key = if ttl > 0 && headers.is_empty() { Some(url.clone()) } else { None };
                if let Some(k) = &cache_key {
                    let cached = {
                        let mut c = self.http_cache.lock().unwrap();
                        c.retain(|_, (at, t, _)| at.elapsed().as_secs() < u64::from(*t));
                        c.get(k).map(|(_, _, r)| r.clone())
                    };
                    if let Some(r) = cached {
                        let _ = self.events.send(NetEvent::HttpResponse { id, ok: r.ok, status: r.status, body: r.body, content_type: r.content_type, error: r.error });
                        return;
                    }
                }
                let Ok(_permit) = self.http_sem.clone().acquire_owned().await else { return };
                let proxy = self.st.lock().unwrap().proxy.clone();
                let u = url.clone();
                let r = tokio::task::spawn_blocking(move || http_fetch(&u, &headers, max_bytes, proxy.as_ref()))
                    .await
                    .unwrap_or_else(|_| HttpResult { ok: false, status: 0, body: String::new(), content_type: String::new(), error: "request task failed".into() });
                if r.ok {
                    if let Some(k) = cache_key {
                        let mut c = self.http_cache.lock().unwrap();
                        if c.len() >= HTTP_CACHE_MAX_ENTRIES {
                            if let Some(oldest) = c.iter().min_by_key(|(_, (at, _, _))| *at).map(|(k, _)| k.clone()) {
                                c.remove(&oldest);
                            }
                        }
                        c.insert(k, (std::time::Instant::now(), ttl, r.clone()));
                    }
                }
                let _ = self.events.send(NetEvent::HttpResponse { id, ok: r.ok, status: r.status, body: r.body, content_type: r.content_type, error: r.error });
            }
        }
    }
}

/// read the lines of a daemon's socket, reconnecting forever
async fn follow(name: &'static str, tx: mpsc::UnboundedSender<String>) {
    loop {
        if let Ok(s) = UnixStream::connect(kvarts_ipc::runtime_dir().join(format!("{name}.sock"))).await {
            let mut lines = BufReader::new(s).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = tx.send(l);
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (events, _) = broadcast::channel(16);
    let core = Arc::new(Core {
        st: Mutex::new(State::default()),
        events: events.clone(),
        paths: Paths::from_env(),
        bus: Default::default(),
        apply: Default::default(),
        http_cache: Default::default(),
        http_sem: Arc::new(tokio::sync::Semaphore::new(4)),
    });

    let (ctx, mut crx) = mpsc::unbounded_channel::<String>();
    tokio::spawn(follow("config", ctx));
    let c = core.clone();
    tokio::spawn(async move {
        while let Some(l) = crx.recv().await {
            if let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str::<ConfigEvent>(&l) {
                c.on_config(values).await;
            }
        }
    });
    // while a proxy is on: is it still there? (a port test every 5 minutes)
    let c = core.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(300)).await;
            c.reach().await;
        }
    });

    let (tx, mut rx) = mpsc::unbounded_channel::<NetCommand>();
    let c = core.clone();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let c = c.clone();
            tokio::spawn(async move { c.handle(cmd).await });
        }
    });
    // the panel's network applet (nm.sock); without a system bus the proxy still works
    tokio::spawn(async {
        if let Err(e) = nm::run().await {
            log(format!("network: {e}"));
        }
    });
    // Bluetooth for the panel's applet and the Settings page (bt.sock)
    tokio::spawn(async {
        if let Err(e) = bt::run().await {
            log(format!("bluetooth: {e}"));
        }
    });
    let c = core.clone();
    let snapshot: kvarts_ipc::Snapshot<NetEvent> = Arc::new(move || c.snapshot());
    let on_cmd: kvarts_ipc::OnCommand<NetCommand> = Arc::new(move |c| {
        let _ = tx.send(c);
    });
    tokio::select! {
        // proxy snapshot events stay free: the shell gives the proxy's environment to every program it starts.
        // HttpFetch commands and HttpResponse events require `net.internet`; proxy control requires `network`.
        r = kvarts_ipc::serve_guarded(
            "net",
            events,
            snapshot,
            on_cmd,
            kvarts_ipc::Guard {
                command: |c| match c {
                    NetCommand::HttpFetch { .. } => Some("net.internet"),
                    _ => Some("network"),
                },
                event: |e, may| match e {
                    NetEvent::HttpResponse { .. } if !may("net.internet") => None,
                    other => Some(other),
                },
            },
        ) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_web_addresses_are_fetched() {
        assert!(super::web_url("https://a.example/x"));
        assert!(super::web_url("http://wpad/proxy.pac"));
        for bad in ["file:///etc/passwd", "ftp://a", "gopher://a", "http://a\nurl = file:///x", "http://a b", ""] {
            assert!(!super::web_url(bad), "{bad}");
        }
        assert!(super::curl_via("file:///etc/passwd", None, &[]).is_err());
        let r = super::http_fetch("file:///etc/passwd", &[], 0, None);
        assert!(!r.ok && r.error.contains("http"));
        assert!(super::valid_header("Accept", "application/json"));
        assert!(!super::valid_header("Proxy-Authorization", "Basic x"));
        assert!(!super::valid_header("X-Bad", "a\nb"));
    }

    use super::*;
    use serde_json::json;

    fn tmp(name: &str) -> Paths {
        let d = std::env::temp_dir().join(format!("kvarts-netd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Paths { home: d.clone(), config: d.join(".config"), data: d.join(".local/share"), record: d.join(".local/state/kvarts/proxy-applied.toml"), runtime: d.join("run"), gnome: false }
    }

    fn cfg(mode: &str) -> Proxy {
        Proxy::from_config(&json!({ "proxy": {
            "mode": mode, "http": { "host": "p.example", "port": 8080 }, "user": "u", "password": "pw",
            "git": true, "npm": true, "pip": true,
        }}))
    }

    /// switch on, then off: the files get what the proxy needs, and off removes that and leaves the rest of the user's files
    #[test]
    fn on_then_off_leaves_the_users_files_as_they_were() {
        let p = tmp("onoff");
        std::fs::create_dir_all(&p.config).unwrap();
        let npmrc = "registry=https://r.example/\n";
        std::fs::write(p.home.join(".npmrc"), npmrc).unwrap();
        let gitconfig = "[user]\n\tname = Me\n";
        std::fs::write(p.home.join(".gitconfig"), gitconfig).unwrap();
        std::fs::write(p.config.join("kioslaverc"), "[Proxy Settings]\nProxyType=0\n").unwrap();
        let mut rec = Record::load(&p.record);
        let logs = apply_files(&cfg("manual"), &p, &mut rec);
        assert!(logs.iter().all(|l| !l.contains("pw")), "{logs:?}");
        let get = |f: &Path| std::fs::read_to_string(f).unwrap();
        assert!(get(&p.runtime.join("proxy.env")).contains("export http_proxy='http://u:pw@p.example:8080'"));
        assert!(get(&p.runtime.join("proxy.fish")).contains("set -gx http_proxy 'http://u:pw@p.example:8080'"));
        assert!(get(&p.config.join("environment.d").join(ENV_D_NAME)).contains("http_proxy=http://u:pw@p.example:8080"));
        assert!(get(&p.config.join("kioslaverc")).contains("ProxyType=1\nhttpProxy=http://p.example 8080"));
        assert!(get(&p.home.join(".gitconfig")).contains("[http]\n\tproxy = http://u:pw@p.example:8080"));
        assert!(get(&p.home.join(".npmrc")).contains("proxy=http://u:pw@p.example:8080"));
        assert!(get(&p.config.join("pip/pip.conf")).contains("[global]\nproxy = http://u:pw@p.example:8080"));
        assert!(!toml::to_string(&rec).unwrap().contains("pw"));
        rec.save(&p.record).unwrap();

        // off, with the record read back from disk, as after a restart of the daemon
        let mut rec = Record::load(&p.record);
        apply_files(&cfg("off"), &p, &mut rec);
        assert_eq!(get(&p.home.join(".npmrc")), npmrc);
        assert_eq!(get(&p.home.join(".gitconfig")), gitconfig);
        assert_eq!(get(&p.config.join("kioslaverc")), "[Proxy Settings]\nProxyType=0\n");
        assert!(!p.config.join("pip/pip.conf").exists());
        assert!(!p.config.join("environment.d").join(ENV_D_NAME).exists());
        let off = get(&p.runtime.join("proxy.env"));
        assert!(!off.contains("export"));
        assert!(rec.entry.is_empty());
        let _ = std::fs::remove_dir_all(&p.home);
    }

    /// a proxy the user set in git before Kvarts, or a file of environment.d that is not ours, are never touched
    #[test]
    fn the_users_own_values_survive() {
        let p = tmp("own");
        std::fs::write(p.home.join(".gitconfig"), "[http]\n\tproxy = http://mine:1\n").unwrap();
        std::fs::create_dir_all(p.config.join("environment.d")).unwrap();
        std::fs::write(p.config.join("environment.d").join(ENV_D_NAME), "http_proxy=mine\n").unwrap();
        let mut rec = Record::default();
        apply_files(&cfg("manual"), &p, &mut rec);
        assert!(std::fs::read_to_string(p.home.join(".gitconfig")).unwrap().contains("http://mine:1"));
        std::fs::write(p.config.join("environment.d").join(ENV_D_NAME), "http_proxy=mine\n").unwrap();
        apply_files(&cfg("off"), &p, &mut rec);
        assert!(std::fs::read_to_string(p.home.join(".gitconfig")).unwrap().contains("http://mine:1"));
        assert!(p.config.join("environment.d").join(ENV_D_NAME).exists(), "not written by us: kept");
        let _ = std::fs::remove_dir_all(&p.home);
    }

    /// nothing is written when the proxy was never on
    #[test]
    fn off_from_the_start_touches_nothing() {
        let p = tmp("never");
        let mut rec = Record::default();
        apply_files(&cfg("off"), &p, &mut rec);
        assert!(!p.config.exists() && !p.home.join(".gitconfig").exists() && !p.home.join(".npmrc").exists());
    }

    #[test]
    fn shell_integration_is_added_once_to_each_shell_that_exists() {
        let p = tmp("shell");
        std::fs::create_dir_all(p.config.join("fish")).unwrap();
        std::fs::write(p.home.join(".bashrc"), "alias a=b").unwrap();
        let (ok, msg) = install_shell_integration(&p);
        assert!(ok, "{msg}");
        let bashrc = std::fs::read_to_string(p.home.join(".bashrc")).unwrap();
        assert_eq!(bashrc.matches(MARK).count(), 1);
        assert!(bashrc.starts_with("alias a=b\n"));
        assert!(std::fs::read_to_string(p.config.join("fish/conf.d/kvarts-proxy.fish")).unwrap().contains("proxy.fish"));
        assert!(p.data.join("kvarts/shell/proxy.bash").exists());
        let (_, again) = install_shell_integration(&p);
        assert!(again.starts_with("already installed"), "{again}");
        assert_eq!(std::fs::read_to_string(p.home.join(".bashrc")).unwrap(), bashrc);
        let _ = std::fs::remove_dir_all(&p.home);
    }

    #[test]
    fn errors_never_show_the_password() {
        assert_eq!(scrub("curl: (5) proxy http://u:s%2Fx@h failed s/x", &["s/x"]), "curl: (5) proxy http://u:***@h failed ***");
        assert!(looks_like_ip("203.0.113.9") && looks_like_ip("2001:db8::1") && !looks_like_ip("<html>"));
        assert_eq!(curl_quote("a\"b"), "\"a\\\"b\"");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::json;

    fn paths(name: &str) -> Paths {
        let d = std::env::temp_dir().join(format!("kvarts-netd-more-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Paths { home: d.clone(), config: d.join(".config"), data: d.join(".local/share"), record: d.join(".local/state/kvarts/proxy-applied.toml"), runtime: d.join("run"), gnome: false }
    }
    fn proxy(v: serde_json::Value) -> Proxy {
        Proxy::from_config(&json!({ "proxy": v }))
    }

    #[test]
    fn curl_quote_escapes_quotes_and_backslashes() {
        assert_eq!(curl_quote("plain"), "\"plain\"");
        assert_eq!(curl_quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(curl_quote("a\\b"), "\"a\\\\b\"");
        assert_eq!(curl_quote(""), "\"\"");
    }

    #[test]
    fn web_url_scheme_case_and_control_characters() {
        assert!(web_url("HTTP://A.example"));
        assert!(web_url("https://a/b?c=d&e=f#g"));
        for bad in ["javascript:alert(1)", "http:/a", "//a", "a.example", "http://a\tb", "http://a\0", " http://a", "https://a\r\nproxy = x"] {
            assert!(!web_url(bad), "{bad:?}");
        }
    }

    #[test]
    fn curl_via_refuses_non_web_addresses_without_running_curl() {
        for u in ["file:///etc/passwd", "ftp://x", "", "http://a\nb"] {
            assert!(curl_via(u, None, &[]).is_err(), "{u:?}");
        }
    }

    #[test]
    fn scrub_hides_plain_and_percent_encoded_secrets() {
        assert_eq!(scrub("407 for user:p@ss", &["p@ss"]), "407 for user:***");
        assert_eq!(scrub("url http://u:p%40ss@h", &["p@ss"]), "url http://u:***@h");
        assert_eq!(scrub("  trimmed  ", &[]), "trimmed");
        assert_eq!(scrub("nothing", &[""]), "nothing", "an empty secret must not blank every gap");
        assert_eq!(scrub(&"x".repeat(500), &[]).len(), 160);
    }

    #[test]
    fn scrub_hides_every_occurrence_and_every_secret() {
        assert_eq!(scrub("aa b aa c bb", &["aa", "bb"]), "*** b *** c ***");
    }

    #[test]
    fn ip_detection() {
        for ok in ["1.2.3.4", "2001:db8::1", "::1", "abcdef"] {
            assert!(looks_like_ip(ok), "{ok}");
        }
        for bad in ["", "hello", "1.2.3.4\n", "1.2.3.4 ", "<html>", &"1".repeat(46)] {
            assert!(!looks_like_ip(bad), "{bad:?}");
        }
        assert!(looks_like_ip(&"1".repeat(45)));
    }

    #[test]
    fn source_line_is_marked_and_shell_specific() {
        for sh in ["bash", "zsh", "fish"] {
            let l = source_line(sh);
            assert!(l.ends_with(MARK), "{sh}");
            assert!(l.contains(&format!("proxy.{sh}")));
        }
        assert!(source_line("fish").contains("and source"));
        assert!(source_line("bash").starts_with("[ -r"));
        assert_eq!(source_line("zsh"), source_line("bash").replace("proxy.bash", "proxy.zsh"));
    }

    #[test]
    fn add_line_is_idempotent_and_keeps_the_rest() {
        let p = paths("addline");
        let rc = p.home.join("sub/.rc");
        assert!(add_line(&rc, "L1 # kvarts-proxy").unwrap());
        assert!(!add_line(&rc, "L2 # kvarts-proxy").unwrap());
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), "L1 # kvarts-proxy\n");
        std::fs::write(&rc, "export A=1").unwrap();
        assert!(add_line(&rc, "L # kvarts-proxy").unwrap());
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), "export A=1\nL # kvarts-proxy\n", "a missing final newline is supplied");
        std::fs::write(&rc, "x\n").unwrap();
        add_line(&rc, "L # kvarts-proxy").unwrap();
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), "x\nL # kvarts-proxy\n");
        std::fs::write(&rc, b"# \xff\n").unwrap();
        assert!(add_line(&rc, "L # kvarts-proxy").is_err());
        assert_eq!(std::fs::read(&rc).unwrap(), b"# \xff\n", "a file that is not text is not lost");
    }

    #[test]
    fn ours_only_for_files_with_the_header() {
        let p = paths("ours");
        let f = p.home.join("f");
        assert!(!ours(&f));
        std::fs::write(&f, "# Written by kvarts-netd. Do not edit\nA=1\n").unwrap();
        assert!(ours(&f));
        std::fs::write(&f, "\n# Written by kvarts-netd").unwrap();
        assert!(!ours(&f), "must start with the header");
        std::fs::write(&f, "mine").unwrap();
        assert!(!ours(&f));
    }

    #[test]
    fn git_config_prefers_the_plain_file_unless_only_xdg_exists() {
        let p = paths("gitcfg");
        assert_eq!(git_config(&p), p.home.join(".gitconfig"));
        std::fs::create_dir_all(p.config.join("git")).unwrap();
        std::fs::write(p.config.join("git/config"), "").unwrap();
        assert_eq!(git_config(&p), p.config.join("git/config"));
        std::fs::write(p.home.join(".gitconfig"), "").unwrap();
        assert_eq!(git_config(&p), p.home.join(".gitconfig"));
    }

    #[test]
    fn shell_files_are_always_written_even_when_off() {
        let p = paths("shellfiles");
        let mut rec = Record::default();
        let logs = apply_files(&proxy(json!({})), &p, &mut rec);
        assert!(logs.is_empty(), "{logs:?}");
        let sh = std::fs::read_to_string(p.runtime.join("proxy.env")).unwrap();
        assert!(sh.contains("unset") && !sh.contains("export "));
        assert!(p.runtime.join("proxy.fish").exists());
        assert!(!p.config.join("environment.d").join(ENV_D_NAME).exists());
    }

    #[test]
    fn manual_writes_env_files_and_off_removes_only_our_environment_d() {
        let p = paths("envd");
        let mut rec = Record::default();
        let on = proxy(json!({"mode":"manual","http":{"host":"p.example","port":1}}));
        apply_files(&on, &p, &mut rec);
        let envd = p.config.join("environment.d").join(ENV_D_NAME);
        assert!(std::fs::read_to_string(&envd).unwrap().contains("http_proxy=http://p.example:1"));
        assert!(std::fs::read_to_string(p.runtime.join("proxy.env")).unwrap().contains("export http_proxy='http://p.example:1'"));
        apply_files(&proxy(json!({})), &p, &mut rec);
        assert!(!envd.exists());
        // a file with that name that is not ours stays
        std::fs::write(&envd, "MINE=1\n").unwrap();
        apply_files(&proxy(json!({})), &p, &mut rec);
        assert_eq!(std::fs::read_to_string(&envd).unwrap(), "MINE=1\n");
    }

    #[test]
    fn shell_files_never_contain_a_password_in_the_kde_file() {
        let p = paths("kdepw");
        let mut rec = Record::default();
        let on = proxy(json!({"mode":"manual","user":"u","password":"s3cret","http":{"host":"h","port":2}}));
        apply_files(&on, &p, &mut rec);
        let kio = std::fs::read_to_string(p.config.join("kioslaverc")).unwrap();
        assert!(kio.contains("ProxyType=1") && !kio.contains("s3cret"));
        let record = std::fs::read_to_string(&p.record).ok().unwrap_or_default();
        assert!(!record.contains("s3cret"));
    }

    #[test]
    fn shell_integration_installs_snippets_and_is_idempotent() {
        let p = paths("integ");
        std::fs::write(p.home.join(".bashrc"), "alias a=b\n").unwrap();
        let (ok, msg) = install_shell_integration(&p);
        assert!(ok, "{msg}");
        for n in ["proxy.bash", "proxy.zsh", "proxy.fish"] {
            assert!(!std::fs::read_to_string(p.data.join("kvarts/shell").join(n)).unwrap().is_empty(), "{n}");
        }
        let rc = std::fs::read_to_string(p.home.join(".bashrc")).unwrap();
        assert!(rc.starts_with("alias a=b\n") && rc.contains(MARK));
        let (ok, msg) = install_shell_integration(&p);
        assert!(ok);
        assert!(msg.starts_with("already installed"), "{msg}");
        assert_eq!(std::fs::read_to_string(p.home.join(".bashrc")).unwrap(), rc);
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now() > 1_577_836_800);
    }
}
