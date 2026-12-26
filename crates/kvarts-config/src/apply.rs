//! Run the `apply` command of a field. Placeholders: `{value}`, `{onoff}` (bool -> on/off),
//! `{some.key}` (any other setting, as the Settings app / configd currently sees it).
use crate::{Field, Kind, Registry};
use serde_json::Value as Json;

fn plain(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 { format!("{}", f as i64) } else { format!("{f}") }
        }
        Json::Array(a) => a.iter().map(plain).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn render(template: &str, value: &Json, lookup: &dyn Fn(&str) -> Option<Json>) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('}') else {
            out.push_str(&rest[a..]);
            rest = "";
            break;
        };
        let name = &rest[a + 1..a + b];
        let rep = match name {
            "value" => quote(&plain(value)),
            "onoff" => (if value.as_bool().unwrap_or(false) { "on" } else { "off" }).to_string(),
            k if k.starts_with('@') => match lookup(&k[1..]) {
                Some(Json::Array(a)) => a.iter().map(|v| quote(&plain(v))).collect::<Vec<_>>().join(" "),
                other => other.map(|v| quote(&plain(&v))).unwrap_or_default(),
            },
            k => quote(&lookup(k).map(|v| plain(&v)).unwrap_or_default()),
        };
        out.push_str(&rep);
        rest = &rest[a + b + 1..];
    }
    out.push_str(rest);
    out
}

/// Fire and forget; returns the command line that was run.
pub fn run(f: &Field, value: &Json, lookup: &dyn Fn(&str) -> Option<Json>) -> Option<String> {
    let t = f.apply.as_ref()?;
    let cmd = render(t, value, lookup);
    run_cmd(&cmd);
    Some(cmd)
}

/// `KVARTS_NO_APPLY=1` (the nested dev session): log commands instead of running them, so a test
/// session never changes the host's volume, radios, keyboard or KWin.
pub fn disabled() -> bool {
    std::env::var_os("KVARTS_NO_APPLY").is_some_and(|v| v != "0" && !v.is_empty())
}

/// Fire and forget a rendered command.
pub fn run_cmd(cmd: &str) {
    if disabled() {
        eprintln!("kvarts-config: not applied (KVARTS_NO_APPLY): {cmd}");
        return;
    }
    // reap the child on a thread, otherwise every apply leaves a zombie behind
    if let Ok(mut child) = std::process::Command::new("sh").arg("-c").arg(&cmd).stdin(std::process::Stdio::null()).spawn() {
        std::thread::spawn(move || { let _ = child.wait(); });
    }
}

/// Run a command and wait (for actions in the Settings app, from a worker thread).
pub fn run_wait(cmd: &str) -> (bool, String) {
    if disabled() {
        return (true, format!("not applied (KVARTS_NO_APPLY): {cmd}"));
    }
    let cmd = format!("exec timeout 30 sh -c {}", quote(cmd));
    match std::process::Command::new("sh").arg("-c").arg(cmd).stdin(std::process::Stdio::null()).output() {
        Ok(o) => {
            let mut t = String::from_utf8_lossy(&o.stdout).to_string();
            t.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), t.lines().last().unwrap_or("").trim().to_string())
        }
        Err(e) => (false, e.to_string()),
    }
}

/// Apply every non-transient, non-action field the user set — in the profile, or a global theme
/// (session start). Defaults are not applied: they would override the system's own state (volume,
/// radios…) at every login. `stored` = is the key set by the user/theme; `get` = its effective value.
pub fn run_all(reg: &Registry, stored: &dyn Fn(&str) -> bool, get: &dyn Fn(&str) -> Option<Json>) {
    let mut ran = std::collections::HashSet::new();
    for f in reg.fields() {
        let Some(t) = &f.apply else { continue };
        if f.transient || f.kind == Kind::Action || !stored(&f.key) {
            continue;
        }
        if let Some(v) = get(&f.key) {
            let cmd = render(t, &v, get);
            if ran.insert(cmd.clone()) {
                eprintln!("kvarts-config: apply at start {}: {cmd}", f.key);
                run_cmd(&cmd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// what the shell makes of the rendered command: a value must come out as one plain word, never as code
    fn through_sh(template: &str, value: Json) -> String {
        let cmd = render(template, &value, &|_| None);
        let out = std::process::Command::new("sh").args(["-c", &cmd]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    #[test]
    fn a_value_is_one_word_whatever_it_holds() {
        for v in ["a b", "'; echo pwned; '", "$(echo pwned)", "`echo pwned`", "x\" && echo pwned", "it's", "a\nb"] {
            assert_eq!(through_sh("printf %s {value}", json!(v)), v, "{v:?}");
        }
    }

    #[test]
    fn another_field_is_quoted_the_same_way() {
        let cmd = render("printf %s {other}", &json!(1), &|k| (k == "other").then(|| json!("$(echo pwned)")));
        let out = std::process::Command::new("sh").args(["-c", &cmd]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "$(echo pwned)");
    }

    #[test]
    fn a_list_is_one_word_per_item() {
        let cmd = render("printf '%s|' {@list}", &json!(0), &|k| (k == "list").then(|| json!(["a b", "$(x)"])));
        let out = std::process::Command::new("sh").args(["-c", &cmd]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "a b|$(x)|");
    }

    #[test]
    fn unclosed_placeholder_keeps_the_rest() {
        assert_eq!(render("echo a {value", &json!(1), &|_| None), "echo a {value");
    }

    #[test]
    fn onoff_follows_the_boolean() {
        assert_eq!(render("{onoff}", &json!(true), &|_| None), "on");
        assert_eq!(render("{onoff}", &json!(false), &|_| None), "off");
    }
}
