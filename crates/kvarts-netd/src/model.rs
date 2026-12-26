//! The proxy setting (`proxy.*` of the profile) as plain data, and everything that is *rendered* from it:
//! URLs, the environment variables, the values for GNOME and KDE. No I/O here, so it is all unit-tested.
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Manual,
    Pac,
}

/// one proxy server with the login that goes with it
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proxy {
    /// what the user chose ("off", "manual", "pac")
    pub mode: Mode,
    pub http: Option<Endpoint>,
    pub https: Option<Endpoint>,
    pub socks: Option<Endpoint>,
    /// `socks5h://` (the proxy resolves names) instead of `socks5://`
    pub socks_dns: bool,
    pub pac_url: String,
    pub bypass: Vec<String>,
    pub git: bool,
    pub npm: bool,
    pub pip: bool,
    pub check_url: String,
}

/// every variable netd manages, in the order they are written (lower and upper case both: tools differ)
pub const VARS: [&str; 10] = [
    "http_proxy", "https_proxy", "all_proxy", "no_proxy", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY",
    // Chromium reads the PAC address from `auto_proxy`
    "auto_proxy",
    // marks an environment that came from Kvarts: a shell removes the variables above only when it is set
    "KVARTS_PROXY",
];


fn text(v: &Value, path: &str) -> String {
    let mut cur = v;
    for p in path.split('.') {
        cur = &cur[p];
    }
    cur.as_str().unwrap_or("").trim().to_string()
}

fn flag(v: &Value, path: &str, default: bool) -> bool {
    let mut cur = v;
    for p in path.split('.') {
        cur = &cur[p];
    }
    cur.as_bool().unwrap_or(default)
}

fn port(v: &Value, path: &str, default: u16) -> u16 {
    let mut cur = v;
    for p in path.split('.') {
        cur = &cur[p];
    }
    cur.as_f64().filter(|f| (1.0..=65535.0).contains(f)).map(|f| f as u16).unwrap_or(default)
}

/// a host name or address as it may appear in a URL: letters, digits, `.`, `-`, `_`, and `:` / `[]` for IPv6
pub fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:[]".contains(c))
}

/// what is typed into a server field: `host:port`, `[v6]:port` or a bare host, with or without `scheme://`.
/// `None` when there is a port and it is not one.
fn split_address(s: &str) -> Option<(String, Option<u16>)> {
    let s = s.split_once("://").map_or(s, |(_, rest)| rest).trim_end_matches('/');
    let (host, port) = match s.rsplit_once(':') {
        // a colon in the host is an IPv6 address: its port needs the brackets
        Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, Some(p.parse().ok().filter(|p| *p > 0)?)),
        _ => (s, None),
    };
    Some((host.trim_start_matches('[').trim_end_matches(']').to_string(), port))
}

/// `a,b, c` -> ["a", "b", "c"]; only characters that can be part of a host, a domain or a network
pub fn parse_bypass(s: &str) -> Vec<String> {
    s.split([',', ';', ' ', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:/*[]".contains(c)))
        .map(str::to_string)
        .collect()
}

/// percent-encoding for the user and password inside a URL: everything but the unreserved characters
pub fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl Endpoint {
    pub fn hostport(&self) -> String {
        let host = if self.host.contains(':') && !self.host.starts_with('[') { format!("[{}]", self.host) } else { self.host.clone() };
        format!("{host}:{}", self.port)
    }

    /// `scheme://user:password@host:port`; the login is left out when there is none
    pub fn url(&self, scheme: &str) -> String {
        let login = match (self.user.is_empty(), self.pass.is_empty()) {
            (true, _) => String::new(),
            (false, true) => format!("{}@", pct(&self.user)),
            (false, false) => format!("{}:{}@", pct(&self.user), pct(&self.pass)),
        };
        format!("{scheme}://{login}{}", self.hostport())
    }

    /// the same without the login: for tooltips and logs, which must never show the password
    pub fn plain(&self) -> String {
        self.hostport()
    }
}

impl Proxy {
    /// from the effective configuration (`values.proxy` of configd's snapshot)
    pub fn from_config(values: &Value) -> Proxy {
        let p = &values["proxy"];
        let mode = match text(p, "mode").as_str() {
            "manual" => Mode::Manual,
            "pac" => Mode::Pac,
            _ => Mode::Off,
        };
        let (user, pass) = (text(p, "user"), p["password"].as_str().unwrap_or("").to_string());
        // a login of one protocol replaces the common one
        let login = |own: &str| -> (String, String) {
            let (u, w) = (text(p, &format!("{own}.user")), p[own]["password"].as_str().unwrap_or("").to_string());
            if u.is_empty() { (user.clone(), pass.clone()) } else { (u, w) }
        };
        let endpoint = |host_key: &str, port_key: &str, dp: u16, creds: (String, String)| -> Option<Endpoint> {
            let (host, own) = split_address(&text(p, host_key))?;
            // `*.port` is what older profiles had next to the host
            let port = own.unwrap_or_else(|| port(p, port_key, dp));
            valid_host(&host).then(|| Endpoint { host, port, user: creds.0, pass: creds.1 })
        };
        let http = endpoint("http.host", "http.port", 3128, login("http"));
        let https = if flag(p, "https.same", true) {
            http.clone()
        } else {
            endpoint("https.host", "https.port", 3128, login("http"))
        };
        let socks = endpoint("socks.host", "socks.port", 1080, login("socks"));
        let bypass = match p["bypass"].as_str() {
            Some(s) => parse_bypass(s),
            None => parse_bypass("localhost,127.0.0.0/8,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,.local"),
        };
        let check_url = text(p, "check_url");
        Proxy {
            mode,
            http,
            https,
            socks,
            socks_dns: flag(p, "socks.dns", true),
            pac_url: text(p, "pac_url"),
            bypass,
            git: flag(p, "git", false),
            npm: flag(p, "npm", false),
            pip: flag(p, "pip", false),
            check_url: if check_url.is_empty() { "https://www.gstatic.com/generate_204".into() } else { check_url },
        }
    }

    /// the mode that is really in force: a manual proxy without any server, or a script without an address, is nothing
    pub fn effective(&self) -> Mode {
        match self.mode {
            Mode::Manual if self.http.is_some() || self.https.is_some() || self.socks.is_some() => Mode::Manual,
            Mode::Pac if !self.pac_url.is_empty() => Mode::Pac,
            _ => Mode::Off,
        }
    }

    pub fn active(&self) -> bool {
        self.effective() != Mode::Off
    }

    pub fn socks_url(&self) -> Option<String> {
        self.socks.as_ref().map(|s| s.url(if self.socks_dns { "socks5h" } else { "socks5" }))
    }

    /// what a program started now should get: `Some(value)` to set, `None` to remove
    pub fn env(&self) -> BTreeMap<String, Option<String>> {
        let mut m: BTreeMap<String, Option<String>> = VARS.iter().copied().map(|v| (v.to_string(), None)).collect();
        let mut put = |names: &[&str], v: String| {
            for n in names {
                m.insert(n.to_string(), Some(v.clone()));
            }
        };
        match self.effective() {
            Mode::Off => {}
            Mode::Pac => {
                put(&["auto_proxy"], self.pac_url.clone());
                put(&["KVARTS_PROXY"], "1".into());
            }
            Mode::Manual => {
                if let Some(h) = &self.http {
                    put(&["http_proxy", "HTTP_PROXY"], h.url("http"));
                }
                if let Some(h) = &self.https {
                    put(&["https_proxy", "HTTPS_PROXY"], h.url("http"));
                }
                if let Some(u) = self.socks_url() {
                    put(&["all_proxy", "ALL_PROXY"], u);
                }
                if !self.bypass.is_empty() {
                    put(&["no_proxy", "NO_PROXY"], self.bypass.join(","));
                }
                put(&["KVARTS_PROXY"], "1".into());
            }
        }
        m
    }

    /// "host:port" of the first server, or the script address: for a tooltip (no login)
    pub fn summary(&self) -> String {
        match self.effective() {
            Mode::Pac => self.pac_url.clone(),
            _ => [&self.http, &self.https, &self.socks].into_iter().flatten().next().map(Endpoint::plain).unwrap_or_default(),
        }
    }

    /// the servers a reachability test should try
    pub fn servers(&self) -> Vec<&Endpoint> {
        let mut v: Vec<&Endpoint> = vec![];
        for e in [&self.http, &self.https, &self.socks].into_iter().flatten() {
            if !v.contains(&e) {
                v.push(e);
            }
        }
        v
    }
}

// ---- shell quoting and the files the shells read --------------------------------------------------------------

pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn fish_quote(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

const HEADER: &str = "# Written by kvarts-netd. Do not edit: it is rewritten whenever the proxy settings change.\n";

/// `proxy.env`: sourced by bash and zsh (and read by `kvarts-ctl proxy exec`). The variables of an earlier proxy are
/// removed first, but only when the environment came from Kvarts (`KVARTS_PROXY`), so a proxy the user set
/// in their own rc file survives while Kvarts is off.
pub fn render_sh(env: &BTreeMap<String, Option<String>>) -> String {
    let names: Vec<&str> = env.keys().map(String::as_str).collect();
    let mut s = format!("{HEADER}if [ -n \"${{KVARTS_PROXY-}}\" ]; then unset {}; fi\n", names.join(" "));
    for (k, v) in env {
        if let Some(v) = v {
            s.push_str(&format!("export {k}={}\n", sh_quote(v)));
        }
    }
    s
}

pub fn render_fish(env: &BTreeMap<String, Option<String>>) -> String {
    let names: Vec<&str> = env.keys().map(String::as_str).collect();
    let mut s = format!("{HEADER}if set -q KVARTS_PROXY; set -e {}; end\n", names.join(" "));
    for (k, v) in env {
        if let Some(v) = v {
            s.push_str(&format!("set -gx {k} {}\n", fish_quote(v)));
        }
    }
    s
}

/// `~/.config/environment.d/90-kvarts-proxy.conf` (systemd reads it at the next login): `NAME=value`, unquoted
pub fn render_environment_d(env: &BTreeMap<String, Option<String>>) -> String {
    let mut s = String::from(HEADER);
    for (k, v) in env {
        if let Some(v) = v {
            s.push_str(&format!("{k}={v}\n"));
        }
    }
    s
}

#[cfg(test)]
/// the file `render_sh` wrote, read back as the variables to set (`kvarts-ctl proxy exec`)
pub fn parse_sh(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("export "))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), unquote_sh(v)))
        .collect()
}

#[cfg(test)]
fn unquote_sh(v: &str) -> String {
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

// ---- GNOME (gsettings / dconf) ------------------------------------------------------------------------------

/// a GVariant string literal as `gsettings` prints it
pub fn gv_str(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

pub fn gv_list(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| gv_str(s)).collect::<Vec<_>>().join(", "))
}

/// GNOME writes a domain as `*.local` where others write `.local`
pub fn gnome_ignore(bypass: &[String]) -> Vec<String> {
    bypass.iter().map(|e| if e.starts_with('.') { format!("*{e}") } else { e.clone() }).collect()
}

pub const GS: &str = "org.gnome.system.proxy";

/// `(schema, key, GVariant text)` for everything GNOME reads. GNOME has no login for HTTPS or SOCKS, only for HTTP.
pub fn gsettings(p: &Proxy) -> Vec<(String, String, String)> {
    let mut v: Vec<(String, String, String)> = vec![];
    let mut add = |schema: &str, key: &str, val: String| v.push((schema.to_string(), key.to_string(), val));
    match p.effective() {
        Mode::Off => return v,
        Mode::Pac => {
            add(GS, "mode", gv_str("auto"));
            add(GS, "autoconfig-url", gv_str(&p.pac_url));
            return v;
        }
        Mode::Manual => {}
    }
    add(GS, "mode", gv_str("manual"));
    add(GS, "ignore-hosts", gv_list(&gnome_ignore(&p.bypass)));
    for (name, ep) in [("http", &p.http), ("https", &p.https), ("socks", &p.socks)] {
        let s = format!("{GS}.{name}");
        add(&s, "host", gv_str(ep.as_ref().map(|e| e.host.as_str()).unwrap_or("")));
        add(&s, "port", ep.as_ref().map(|e| e.port.to_string()).unwrap_or_else(|| "0".into()));
    }
    let h = format!("{GS}.http");
    let login = p.http.as_ref().filter(|e| !e.user.is_empty());
    add(&h, "use-authentication", login.is_some().to_string());
    add(&h, "authentication-user", gv_str(login.map(|e| e.user.as_str()).unwrap_or("")));
    add(&h, "authentication-password", gv_str(login.map(|e| e.pass.as_str()).unwrap_or("")));
    v
}

// ---- KDE (kioslaverc) -------------------------------------------------------------------------------------

pub const KIO_SECTION: &str = "Proxy Settings";

/// KDE writes a server as `http://host port`
fn kde_server(scheme: &str, e: &Endpoint) -> String {
    let host = if e.host.contains(':') && !e.host.starts_with('[') { format!("[{}]", e.host) } else { e.host.clone() };
    format!("{scheme}://{host} {}", e.port)
}

/// `(key, value)` of `[Proxy Settings]`. KDE keeps no login here: its programs ask for it.
pub fn kioslaverc(p: &Proxy) -> Vec<(String, String)> {
    let mut v = vec![];
    match p.effective() {
        Mode::Off => {}
        Mode::Pac => {
            v.push(("ProxyType".into(), "2".into()));
            v.push(("Proxy Config Script".into(), p.pac_url.clone()));
        }
        Mode::Manual => {
            v.push(("ProxyType".into(), "1".into()));
            if let Some(e) = &p.http {
                v.push(("httpProxy".into(), kde_server("http", e)));
            }
            if let Some(e) = &p.https {
                v.push(("httpsProxy".into(), kde_server("http", e)));
            }
            if let Some(e) = &p.socks {
                v.push(("socksProxy".into(), kde_server("socks", e)));
            }
            v.push(("NoProxyFor".into(), p.bypass.join(",")));
            v.push(("ReversedException".into(), "false".into()));
        }
    }
    v
}

// ---- git, npm, pip ------------------------------------------------------------------------------------------

/// the proxy URL for programs that take one: HTTP(S) first, SOCKS when there is nothing else
fn tool_url(p: &Proxy, allow_socks: bool) -> Option<String> {
    p.https.as_ref().or(p.http.as_ref()).map(|e| e.url("http")).or_else(|| if allow_socks { p.socks_url() } else { None })
}

/// git has one `http.proxy` for http and https (there is no `https.proxy` key)
pub fn git_keys(p: &Proxy) -> Vec<(String, String)> {
    if !p.git || p.effective() != Mode::Manual {
        return vec![];
    }
    tool_url(p, true).map(|u| vec![("proxy".to_string(), u)]).unwrap_or_default()
}

/// npm cannot use SOCKS
pub fn npm_keys(p: &Proxy) -> Vec<(String, String)> {
    if !p.npm || p.effective() != Mode::Manual {
        return vec![];
    }
    let mut v = vec![];
    if let Some(e) = &p.http {
        v.push(("proxy".to_string(), e.url("http")));
    }
    if let Some(e) = &p.https {
        v.push(("https-proxy".to_string(), e.url("http")));
    }
    v
}

pub fn pip_keys(p: &Proxy) -> Vec<(String, String)> {
    if !p.pip || p.effective() != Mode::Manual {
        return vec![];
    }
    tool_url(p, true).map(|u| vec![("proxy".to_string(), u)]).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg() -> Value {
        json!({ "proxy": {
            "mode": "manual",
            "http": { "host": "proxy.example", "port": 3128 },
            "https": { "same": true },
            "socks": { "host": "10.0.0.5", "port": 1080, "dns": true },
            "user": "al ice@corp", "password": "p:@/ss%w'rd",
            "bypass": "localhost, .local,10.0.0.0/8",
        }})
    }

    #[test]
    fn credentials_are_percent_encoded() {
        let p = Proxy::from_config(&cfg());
        let e = p.env();
        assert_eq!(e["http_proxy"].as_deref(), Some("http://al%20ice%40corp:p%3A%40%2Fss%25w%27rd@proxy.example:3128"));
        // HTTPS goes through the same server, still over a plain http:// proxy URL
        assert_eq!(e["https_proxy"], e["http_proxy"]);
        assert_eq!(e["HTTP_PROXY"], e["http_proxy"]);
        assert_eq!(pct("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(pct("é"), "%C3%A9");
    }

    #[test]
    fn socks_resolves_names_remotely_unless_told_otherwise() {
        let mut c = cfg();
        let p = Proxy::from_config(&c);
        assert_eq!(p.env()["all_proxy"].as_deref(), Some("socks5h://al%20ice%40corp:p%3A%40%2Fss%25w%27rd@10.0.0.5:1080"));
        c["proxy"]["socks"]["dns"] = json!(false);
        assert!(Proxy::from_config(&c).env()["ALL_PROXY"].as_deref().unwrap().starts_with("socks5://"));
    }

    #[test]
    fn no_proxy_is_a_clean_list_and_vars_come_in_both_cases() {
        let e = Proxy::from_config(&cfg()).env();
        assert_eq!(e["no_proxy"].as_deref(), Some("localhost,.local,10.0.0.0/8"));
        assert_eq!(e["NO_PROXY"], e["no_proxy"]);
        assert_eq!(e["KVARTS_PROXY"].as_deref(), Some("1"));
        assert_eq!(parse_bypass("a;b c,,d/8;$(x)"), vec!["a", "b", "c", "d/8"]);
    }

    #[test]
    fn per_protocol_login_replaces_the_common_one() {
        let mut c = cfg();
        c["proxy"]["socks"]["user"] = json!("bob");
        c["proxy"]["socks"]["password"] = json!("s3");
        let p = Proxy::from_config(&c);
        assert_eq!(p.socks.as_ref().unwrap().user, "bob");
        assert_eq!(p.socks_url().unwrap(), "socks5h://bob:s3@10.0.0.5:1080");
        assert_eq!(p.http.as_ref().unwrap().user, "al ice@corp");
        // no login at all: no `@`
        let mut c = cfg();
        c["proxy"]["user"] = json!("");
        assert_eq!(Proxy::from_config(&c).env()["http_proxy"].as_deref(), Some("http://proxy.example:3128"));
    }

    #[test]
    fn separate_https_proxy_and_ipv6() {
        let mut c = cfg();
        c["proxy"]["https"] = json!({ "same": false, "host": "::1", "port": 8443 });
        let p = Proxy::from_config(&c);
        assert!(p.env()["https_proxy"].as_deref().unwrap().ends_with("@[::1]:8443"));
        // a host that is not a host is dropped, never written to a shell file
        c["proxy"]["http"]["host"] = json!("a b; rm -rf ~");
        assert!(Proxy::from_config(&c).http.is_none());
    }

    #[test]
    fn address_carries_its_port() {
        let at = |a: &str| Proxy::from_config(&json!({ "proxy": { "mode": "manual", "http": { "host": a } } })).http.map(|e| e.hostport());
        assert_eq!(at("127.0.0.1:10809").as_deref(), Some("127.0.0.1:10809"));
        assert_eq!(at("http://127.0.0.1:10809/").as_deref(), Some("127.0.0.1:10809"));
        assert_eq!(at("proxy.example").as_deref(), Some("proxy.example:3128"));
        assert_eq!(at("[::1]:8080").as_deref(), Some("[::1]:8080"));
        assert_eq!(at("::1").as_deref(), Some("[::1]:3128"));
        assert_eq!(at("h:99999"), None);
        assert_eq!(at("h:"), None);
    }

    #[test]
    fn off_and_empty_remove_everything() {
        let mut c = cfg();
        c["proxy"]["mode"] = json!("off");
        let p = Proxy::from_config(&c);
        assert!(!p.active());
        assert!(p.env().values().all(Option::is_none));
        // manual with no server is no proxy either
        let p = Proxy::from_config(&json!({ "proxy": { "mode": "manual" } }));
        assert_eq!(p.effective(), Mode::Off);
        assert_eq!(p.mode, Mode::Manual);
    }

    #[test]
    fn pac_gives_chromium_its_auto_proxy_and_nothing_else() {
        let p = Proxy::from_config(&json!({ "proxy": { "mode": "pac", "pac_url": "http://wpad/proxy.pac", "http": { "host": "h" } } }));
        let e = p.env();
        assert_eq!(e["auto_proxy"].as_deref(), Some("http://wpad/proxy.pac"));
        assert_eq!(e["http_proxy"], None);
        assert_eq!(kioslaverc(&p), vec![("ProxyType".into(), "2".into()), ("Proxy Config Script".into(), "http://wpad/proxy.pac".into())]);
        let g = gsettings(&p);
        assert_eq!(g[0].2, "'auto'");
        assert_eq!(g[1], (GS.to_string(), "autoconfig-url".to_string(), "'http://wpad/proxy.pac'".to_string()));
    }

    #[test]
    fn shell_files_quote_and_unset_only_kvarts_variables() {
        let e = Proxy::from_config(&cfg()).env();
        let sh = render_sh(&e);
        assert!(sh.contains("if [ -n \"${KVARTS_PROXY-}\" ]; then unset "));
        assert!(sh.contains("export no_proxy='localhost,.local,10.0.0.0/8'\n"));
        assert_eq!(parse_sh(&sh).get("https_proxy"), e["https_proxy"].as_ref());
        let fish = render_fish(&e);
        assert!(fish.contains("if set -q KVARTS_PROXY; set -e "));
        assert!(fish.contains("set -gx no_proxy 'localhost,.local,10.0.0.0/8'\n"));
        // off: only the guarded unset
        let off = render_sh(&Proxy::from_config(&json!({})).env());
        assert!(!off.contains("export "));
        assert_eq!(sh_quote("a'b"), "'a'\\''b'");
        assert_eq!(unquote_sh(&sh_quote("a'b c")), "a'b c");
        assert_eq!(fish_quote("a'b\\"), "'a\\'b\\\\'");
    }

    #[test]
    fn environment_d_has_plain_assignments() {
        let s = render_environment_d(&Proxy::from_config(&cfg()).env());
        assert!(s.contains("\nhttp_proxy=http://al%20ice%40corp:"));
        assert!(!s.contains('\''));
    }

    #[test]
    fn gnome_values() {
        let g = gsettings(&Proxy::from_config(&cfg()));
        let get = |s: &str, k: &str| g.iter().find(|(a, b, _)| a == s && b == k).map(|x| x.2.clone());
        assert_eq!(get(GS, "mode").as_deref(), Some("'manual'"));
        // `.local` is written `*.local` for GNOME
        assert_eq!(get(GS, "ignore-hosts").as_deref(), Some("['localhost', '*.local', '10.0.0.0/8']"));
        assert_eq!(get("org.gnome.system.proxy.http", "host").as_deref(), Some("'proxy.example'"));
        assert_eq!(get("org.gnome.system.proxy.http", "port").as_deref(), Some("3128"));
        assert_eq!(get("org.gnome.system.proxy.http", "use-authentication").as_deref(), Some("true"));
        assert_eq!(get("org.gnome.system.proxy.http", "authentication-password").as_deref(), Some("'p:@/ss%w\\'rd'"));
        assert_eq!(get("org.gnome.system.proxy.socks", "host").as_deref(), Some("'10.0.0.5'"));
        assert_eq!(gv_str("a\\b"), "'a\\\\b'");
        assert!(gsettings(&Proxy::from_config(&json!({}))).is_empty());
    }

    #[test]
    fn kde_values() {
        let k = kioslaverc(&Proxy::from_config(&cfg()));
        let get = |n: &str| k.iter().find(|(a, _)| a == n).map(|x| x.1.clone());
        assert_eq!(get("ProxyType").as_deref(), Some("1"));
        assert_eq!(get("httpProxy").as_deref(), Some("http://proxy.example 3128"));
        assert_eq!(get("httpsProxy").as_deref(), Some("http://proxy.example 3128"));
        assert_eq!(get("socksProxy").as_deref(), Some("socks://10.0.0.5 1080"));
        assert_eq!(get("NoProxyFor").as_deref(), Some("localhost,.local,10.0.0.0/8"));
        // the password never goes to a KDE file
        assert!(k.iter().all(|(_, v)| !v.contains("ss")));
    }

    #[test]
    fn tools_follow_their_switch_and_their_abilities() {
        let mut c = cfg();
        assert!(git_keys(&Proxy::from_config(&c)).is_empty());
        c["proxy"]["git"] = json!(true);
        c["proxy"]["npm"] = json!(true);
        c["proxy"]["pip"] = json!(true);
        let p = Proxy::from_config(&c);
        assert!(git_keys(&p)[0].1.starts_with("http://al%20ice%40corp:"));
        assert_eq!(npm_keys(&p).iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["proxy", "https-proxy"]);
        // SOCKS only: git and pip can use it, npm cannot
        c["proxy"]["http"]["host"] = json!("");
        let p = Proxy::from_config(&c);
        assert!(git_keys(&p)[0].1.starts_with("socks5h://"));
        assert!(pip_keys(&p)[0].1.starts_with("socks5h://"));
        assert!(npm_keys(&p).is_empty());
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::json;

    fn ep(host: &str, port: u16, user: &str, pass: &str) -> Endpoint {
        Endpoint { host: host.into(), port, user: user.into(), pass: pass.into() }
    }
    fn proxy(v: Value) -> Proxy {
        Proxy::from_config(&json!({ "proxy": v }))
    }
    fn manual() -> Proxy {
        proxy(json!({"mode":"manual","http":{"host":"h.example","port":8080}}))
    }

    #[test]
    fn valid_host_accepts_names_and_ipv6_and_rejects_the_rest() {
        for h in ["localhost", "a.b-c_d", "10.0.0.1", "::1", "[::1]", "x"] {
            assert!(valid_host(h), "{h}");
        }
        for h in ["", "bad host", "a/b", "h@x", "h;rm", "ü", "a'b"] {
            assert!(!valid_host(h), "{h}");
        }
        assert!(valid_host(&"a".repeat(253)));
        assert!(!valid_host(&"a".repeat(254)));
    }

    #[test]
    fn split_address_forms() {
        assert_eq!(split_address("host"), Some(("host".into(), None)));
        assert_eq!(split_address("host:8080"), Some(("host".into(), Some(8080))));
        assert_eq!(split_address("http://host:3128/"), Some(("host".into(), Some(3128))));
        assert_eq!(split_address("socks5://h"), Some(("h".into(), None)));
        assert_eq!(split_address("[::1]:80"), Some(("::1".into(), Some(80))));
        assert_eq!(split_address("::1"), Some(("::1".into(), None)));
        assert_eq!(split_address("[::1]"), Some(("::1".into(), None)));
    }

    #[test]
    fn split_address_bad_ports_are_rejected() {
        for s in ["host:abc", "host:0", "host:70000", "host:", "host:-1"] {
            assert_eq!(split_address(s), None, "{s}");
        }
    }

    #[test]
    fn parse_bypass_separators_and_filtering() {
        assert_eq!(parse_bypass("a,b; c\nd"), ["a", "b", "c", "d"]);
        assert_eq!(parse_bypass(" , ,, "), Vec::<String>::new());
        assert_eq!(parse_bypass("10.0.0.0/8,*.corp,[::1],.local"), ["10.0.0.0/8", "*.corp", "[::1]", ".local"]);
        // an entry with a character that could break a shell or a URL is dropped whole
        assert_eq!(parse_bypass("ok,bad'x,$(rm),fine.com"), ["ok", "fine.com"]);
        assert!(parse_bypass("").is_empty());
    }

    #[test]
    fn pct_encodes_everything_but_unreserved() {
        assert_eq!(pct("AZaz09-._~"), "AZaz09-._~");
        assert_eq!(pct("a b"), "a%20b");
        assert_eq!(pct("@:/?#%"), "%40%3A%2F%3F%23%25");
        assert_eq!(pct("é"), "%C3%A9");
        assert_eq!(pct(""), "");
    }

    #[test]
    fn hostport_brackets_ipv6_once() {
        assert_eq!(ep("h", 1, "", "").hostport(), "h:1");
        assert_eq!(ep("::1", 80, "", "").hostport(), "[::1]:80");
        assert_eq!(ep("[::1]", 80, "", "").hostport(), "[::1]:80");
    }

    #[test]
    fn url_login_shapes() {
        assert_eq!(ep("h", 1, "", "").url("http"), "http://h:1");
        assert_eq!(ep("h", 1, "", "ignored").url("http"), "http://h:1", "a password without a user is dropped");
        assert_eq!(ep("h", 1, "u", "").url("http"), "http://u@h:1");
        assert_eq!(ep("h", 1, "u", "p").url("socks5h"), "socks5h://u:p@h:1");
        assert_eq!(ep("h", 1, "a b", "c:d").url("http"), "http://a%20b:c%3Ad@h:1");
    }

    #[test]
    fn plain_never_has_a_login() {
        assert_eq!(ep("h", 9, "u", "secret").plain(), "h:9");
    }

    #[test]
    fn mode_names_and_unknown_modes() {
        assert_eq!(proxy(json!({"mode":"off"})).mode, Mode::Off);
        assert_eq!(proxy(json!({"mode":"manual"})).mode, Mode::Manual);
        assert_eq!(proxy(json!({"mode":"pac"})).mode, Mode::Pac);
        assert_eq!(proxy(json!({"mode":"bogus"})).mode, Mode::Off);
        assert_eq!(proxy(json!({"mode":" manual "})).mode, Mode::Manual, "text is trimmed");
        assert_eq!(Proxy::from_config(&json!(null)).mode, Mode::Off);
        assert_eq!(Proxy::from_config(&json!({})).mode, Mode::Off);
    }

    #[test]
    fn effective_mode_needs_something_to_use() {
        assert_eq!(proxy(json!({"mode":"manual"})).effective(), Mode::Off);
        assert!(!proxy(json!({"mode":"manual"})).active());
        assert_eq!(manual().effective(), Mode::Manual);
        assert!(manual().active());
        assert_eq!(proxy(json!({"mode":"pac"})).effective(), Mode::Off);
        assert_eq!(proxy(json!({"mode":"pac","pac_url":"http://x/p.pac"})).effective(), Mode::Pac);
        // only a socks server is enough for manual
        assert_eq!(proxy(json!({"mode":"manual","socks":{"host":"s"}})).effective(), Mode::Manual);
    }

    #[test]
    fn default_ports() {
        let p = proxy(json!({"mode":"manual","http":{"host":"h"},"socks":{"host":"s"}}));
        assert_eq!(p.http.unwrap().port, 3128);
        assert_eq!(p.socks.unwrap().port, 1080);
    }

    #[test]
    fn out_of_range_ports_fall_back_to_default() {
        for bad in [json!(0), json!(70000), json!(-5), json!("80"), json!(null)] {
            let p = proxy(json!({"mode":"manual","http":{"host":"h","port":bad}}));
            assert_eq!(p.http.unwrap().port, 3128);
        }
        let p = proxy(json!({"mode":"manual","http":{"host":"h","port":65535}}));
        assert_eq!(p.http.unwrap().port, 65535);
    }

    #[test]
    fn port_in_the_address_beats_the_port_field() {
        let p = proxy(json!({"mode":"manual","http":{"host":"h:9999","port":1111}}));
        assert_eq!(p.http.unwrap().port, 9999);
    }

    #[test]
    fn invalid_host_means_no_endpoint() {
        let p = proxy(json!({"mode":"manual","http":{"host":"bad host"},"socks":{"host":"a:zzz"}}));
        assert!(p.http.is_none() && p.socks.is_none());
        assert_eq!(p.effective(), Mode::Off);
    }

    #[test]
    fn scheme_prefix_in_host_is_stripped() {
        let p = proxy(json!({"mode":"manual","http":{"host":"http://h.example:81/"}}));
        let e = p.http.unwrap();
        assert_eq!((e.host.as_str(), e.port), ("h.example", 81));
    }

    #[test]
    fn https_follows_http_unless_told_otherwise() {
        let p = manual();
        assert_eq!(p.https, p.http);
        let p = proxy(json!({"mode":"manual","http":{"host":"a"},"https":{"same":false,"host":"b","port":444}}));
        assert_eq!(p.https.as_ref().unwrap().host, "b");
        assert_eq!(p.https.as_ref().unwrap().port, 444);
        let p = proxy(json!({"mode":"manual","http":{"host":"a"},"https":{"same":false}}));
        assert!(p.https.is_none());
    }

    #[test]
    fn login_inheritance() {
        let p = proxy(json!({"mode":"manual","user":"common","password":"cp","http":{"host":"a"},"socks":{"host":"s","user":"su","password":"sp"}}));
        assert_eq!((p.http.as_ref().unwrap().user.as_str(), p.http.as_ref().unwrap().pass.as_str()), ("common", "cp"));
        assert_eq!((p.socks.as_ref().unwrap().user.as_str(), p.socks.as_ref().unwrap().pass.as_str()), ("su", "sp"));
    }

    #[test]
    fn password_is_not_trimmed_but_user_is() {
        let p = proxy(json!({"mode":"manual","user":" u ","password":" p ","http":{"host":"a"}}));
        let e = p.http.unwrap();
        assert_eq!((e.user.as_str(), e.pass.as_str()), ("u", " p "));
    }

    #[test]
    fn bypass_default_and_explicit_empty() {
        let p = proxy(json!({"mode":"manual","http":{"host":"a"}}));
        assert!(p.bypass.contains(&"localhost".to_string()) && p.bypass.contains(&"192.168.0.0/16".to_string()));
        let p = proxy(json!({"mode":"manual","http":{"host":"a"},"bypass":""}));
        assert!(p.bypass.is_empty());
        let e = p.env();
        assert_eq!(e["no_proxy"], None);
        assert_eq!(e["NO_PROXY"], None);
    }

    #[test]
    fn check_url_default_and_custom() {
        assert_eq!(proxy(json!({})).check_url, "https://www.gstatic.com/generate_204");
        assert_eq!(proxy(json!({"check_url":" http://c/ "})).check_url, "http://c/");
    }

    #[test]
    fn tool_switches_default_off() {
        let p = manual();
        assert!(!p.git && !p.npm && !p.pip);
        assert!(p.socks_dns, "socks5h by default");
    }

    #[test]
    fn socks_url_scheme_depends_on_dns_flag() {
        let p = proxy(json!({"mode":"manual","socks":{"host":"s","dns":false}}));
        assert_eq!(p.socks_url().as_deref(), Some("socks5://s:1080"));
        let p = proxy(json!({"mode":"manual","socks":{"host":"s"}}));
        assert_eq!(p.socks_url().as_deref(), Some("socks5h://s:1080"));
        assert_eq!(manual().socks_url(), None);
    }

    #[test]
    fn env_always_lists_every_variable() {
        for p in [proxy(json!({})), manual(), proxy(json!({"mode":"pac","pac_url":"http://x"}))] {
            let e = p.env();
            assert_eq!(e.len(), VARS.len());
            for v in VARS {
                assert!(e.contains_key(v), "{v}");
            }
        }
    }

    #[test]
    fn env_off_sets_nothing() {
        assert!(proxy(json!({"mode":"off","http":{"host":"h"}})).env().values().all(Option::is_none));
    }

    #[test]
    fn env_pac_sets_only_auto_proxy_and_marker() {
        let e = proxy(json!({"mode":"pac","pac_url":"http://x/p.pac","http":{"host":"h"}})).env();
        let set: Vec<&str> = e.iter().filter(|(_, v)| v.is_some()).map(|(k, _)| k.as_str()).collect();
        assert_eq!(set, ["KVARTS_PROXY", "auto_proxy"]);
        assert_eq!(e["auto_proxy"].as_deref(), Some("http://x/p.pac"));
    }

    #[test]
    fn env_manual_both_cases_and_marker() {
        let e = manual().env();
        assert_eq!(e["http_proxy"], e["HTTP_PROXY"]);
        assert_eq!(e["https_proxy"], e["HTTPS_PROXY"]);
        assert_eq!(e["http_proxy"].as_deref(), Some("http://h.example:8080"));
        assert_eq!(e["KVARTS_PROXY"].as_deref(), Some("1"));
        assert_eq!(e["all_proxy"], None);
        assert_eq!(e["auto_proxy"], None);
    }

    #[test]
    fn summary_has_no_password() {
        let p = proxy(json!({"mode":"manual","user":"u","password":"secret","http":{"host":"h","port":1}}));
        assert_eq!(p.summary(), "h:1");
        assert_eq!(proxy(json!({"mode":"pac","pac_url":"http://x/p"})).summary(), "http://x/p");
        assert_eq!(proxy(json!({})).summary(), "");
    }

    #[test]
    fn servers_are_deduplicated() {
        assert_eq!(manual().servers().len(), 1);
        let p = proxy(json!({"mode":"manual","http":{"host":"a"},"https":{"same":false,"host":"b"},"socks":{"host":"a","port":3128}}));
        // socks "a:3128" equals the http endpoint (same host, port, login)
        assert_eq!(p.servers().len(), 2);
        assert!(proxy(json!({})).servers().is_empty());
    }

    #[test]
    fn quoting() {
        assert_eq!(sh_quote(""), "''");
        assert_eq!(sh_quote("$HOME `x`"), "'$HOME `x`'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(fish_quote("$HOME"), "'$HOME'");
        assert_eq!(fish_quote("a\\b'c"), "'a\\\\b\\'c'");
    }

    #[test]
    fn sh_roundtrip_of_hostile_values() {
        for v in ["plain", "a'b", "'", "''", "a b\tc", "$(x) `y` \"z\" \\", "ünï"] {
            assert_eq!(unquote_sh(&sh_quote(v)), v, "{v}");
        }
    }

    #[test]
    fn rendered_sh_roundtrips_through_parse() {
        let e = proxy(json!({"mode":"manual","user":"u'x","password":"p w$","http":{"host":"h"}})).env();
        let back = parse_sh(&render_sh(&e));
        for (k, v) in &e {
            assert_eq!(back.get(k), v.as_ref(), "{k}");
        }
    }

    #[test]
    fn render_off_files_have_header_and_unset_only() {
        let e = proxy(json!({})).env();
        let sh = render_sh(&e);
        assert!(sh.starts_with("# Written by kvarts-netd."));
        assert_eq!(sh.lines().count(), 2);
        let fish = render_fish(&e);
        assert!(!fish.contains("set -gx"));
        let d = render_environment_d(&e);
        assert_eq!(d.lines().count(), 1, "just the header");
    }

    #[test]
    fn render_fish_assignments() {
        let s = render_fish(&manual().env());
        assert!(s.contains("set -gx http_proxy 'http://h.example:8080'\n"));
        assert!(s.contains("set -gx KVARTS_PROXY '1'\n"));
    }

    #[test]
    fn variable_order_is_stable_and_sorted() {
        let sh = render_sh(&manual().env());
        let exports: Vec<&str> = sh.lines().filter_map(|l| l.strip_prefix("export ")).map(|l| l.split('=').next().unwrap()).collect();
        let mut sorted = exports.clone();
        sorted.sort();
        assert_eq!(exports, sorted);
    }

    #[test]
    fn gv_list_formats() {
        assert_eq!(gv_list(&[]), "[]");
        assert_eq!(gv_list(&["a".into()]), "['a']");
        assert_eq!(gv_list(&["a".into(), "b'c".into()]), "['a', 'b\\'c']");
        assert_eq!(gv_str(""), "''");
    }

    #[test]
    fn gnome_ignore_only_rewrites_leading_dot() {
        let r = gnome_ignore(&[".local".into(), "a.b".into(), "*.x".into(), "10.0.0.0/8".into()]);
        assert_eq!(r, ["*.local", "a.b", "*.x", "10.0.0.0/8"]);
    }

    #[test]
    fn gnome_pac() {
        let g = gsettings(&proxy(json!({"mode":"pac","pac_url":"http://x/p"})));
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].2, "'auto'");
        assert_eq!(g[1].1, "autoconfig-url");
        assert_eq!(g[1].2, "'http://x/p'");
    }

    #[test]
    fn gnome_missing_servers_are_blank_with_port_zero() {
        let g = gsettings(&manual());
        let get = |s: &str, k: &str| g.iter().find(|(a, b, _)| a == s && b == k).map(|x| x.2.clone()).unwrap();
        assert_eq!(get("org.gnome.system.proxy.socks", "host"), "''");
        assert_eq!(get("org.gnome.system.proxy.socks", "port"), "0");
        assert_eq!(get("org.gnome.system.proxy.http", "use-authentication"), "false");
        assert_eq!(get("org.gnome.system.proxy.http", "authentication-user"), "''");
    }

    #[test]
    fn kde_pac_and_off() {
        let k = kioslaverc(&proxy(json!({"mode":"pac","pac_url":"http://x/p"})));
        assert_eq!(k, [("ProxyType".to_string(), "2".to_string()), ("Proxy Config Script".into(), "http://x/p".into())]);
        assert!(kioslaverc(&proxy(json!({}))).is_empty());
    }

    #[test]
    fn kde_ipv6_is_bracketed() {
        let k = kioslaverc(&proxy(json!({"mode":"manual","http":{"host":"::1","port":8}})));
        assert!(k.contains(&("httpProxy".to_string(), "http://[::1] 8".to_string())));
        assert!(k.contains(&("ReversedException".to_string(), "false".to_string())));
    }

    #[test]
    fn tools_do_nothing_unless_manual() {
        let p = proxy(json!({"mode":"pac","pac_url":"http://x","git":true,"npm":true,"pip":true,"http":{"host":"h"}}));
        assert!(git_keys(&p).is_empty() && npm_keys(&p).is_empty() && pip_keys(&p).is_empty());
    }

    #[test]
    fn tools_prefer_https_endpoint() {
        let p = proxy(json!({"mode":"manual","git":true,"pip":true,"http":{"host":"a"},"https":{"same":false,"host":"b"}}));
        assert_eq!(git_keys(&p), [("proxy".to_string(), "http://b:3128".to_string())]);
        assert_eq!(pip_keys(&p), git_keys(&p));
    }

    #[test]
    fn npm_has_separate_keys_for_http_and_https() {
        let p = proxy(json!({"mode":"manual","npm":true,"http":{"host":"a"},"https":{"same":false,"host":"b"}}));
        assert_eq!(npm_keys(&p), [("proxy".to_string(), "http://a:3128".to_string()), ("https-proxy".to_string(), "http://b:3128".to_string())]);
    }
}
