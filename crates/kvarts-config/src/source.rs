//! Runtime choice providers: lists the Settings app fills into `choice` fields (`source = "..."`).
//! Each returns (value, label). Failures give an empty list, never an error.
use crate::i18n::tr_noop;
use std::process::Command;

fn out(cmd: &str, args: &[&str]) -> String {
    Command::new("timeout").arg("5").arg(cmd).args(args).stdin(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

pub fn list(source: &str) -> Vec<(String, String)> {
    match source {
        "locales" => locales(),
        "sinks" => wpctl("Sinks"),
        "sources" => wpctl("Sources"),
        // by node name, which stays the same after a restart (the ids of "sinks"/"sources" do not)
        "speakers" => nodes(&out("pw-dump", &["-N"]), "Audio/Sink"),
        "mics" => nodes(&out("pw-dump", &["-N"]), "Audio/Source"),
        "outputs" => outputs(),
        "wifi" => wifi(),
        "bluetooth" => bluetooth(),
        "layouts" => layouts(),
        "decorations" => decorations(),
        "icons" => icon_themes(false),
        "cursors" => icon_themes(true),
        "soundthemes" => sound_themes(),
        "qtstyles" => qt_styles(),
        "gtkthemes" => gtk_themes(),
        "kvantum" => kvantum(),
        "animations" => crate::packages::cards("animations").into_iter().map(|c| (c.id, c.name)).collect(),
        "kwin-open" => kwin_effects(&[("fade", tr_noop("Fade")), ("glide", tr_noop("Glide")), ("scale", tr_noop("Scale"))], true),
        "kwin-minimize" => kwin_effects(&[("magiclamp", tr_noop("Magic Lamp")), ("squash", tr_noop("Squash"))], false),
        "kwin-desktop" => kwin_effects(&[("slide", tr_noop("Slide")), ("fadedesktop", tr_noop("Fade"))], false),
        _ => vec![],
    }
}

/// canonical form to match `en_US.utf8` from `locale -a` against `en_US.UTF-8` from `/etc/locale.gen`
fn norm_locale(s: &str) -> String {
    s.to_lowercase().replace('-', "")
}

/// parse available UTF-8 locales from `/etc/locale.gen` text (commented or uncommented)
fn locale_gen_entries(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let s = line.trim().trim_start_matches('#').trim();
        let Some(name) = s.split_whitespace().next() else { continue };
        if name.to_lowercase().contains("utf-8") && !name.starts_with("C.") && name != "C" && name != "POSIX" && name.contains('_') {
            out.push(name.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn locales() -> Vec<(String, String)> {
    let installed: Vec<String> = out("locale", &["-a"])
        .lines()
        .filter(|l| l.to_lowercase().contains("utf") && !l.starts_with("C.") && *l != "C" && *l != "POSIX")
        .map(|l| {
            // normalise `en_US.utf8` -> `en_US.UTF-8` so it matches /etc/locale.gen and LANG conventions
            if let Some(base) = l.strip_suffix(".utf8") { format!("{base}.UTF-8") } else { l.to_string() }
        })
        .collect();
    let installed_set: std::collections::HashSet<String> = installed.iter().map(|s| norm_locale(s)).collect();
    let mut v: Vec<(String, String)> = installed.into_iter().map(|l| (l.clone(), l)).collect();
    if let Ok(text) = std::fs::read_to_string("/etc/locale.gen") {
        let suffix = crate::i18n::tr("install");
        for l in locale_gen_entries(&text) {
            if !installed_set.contains(&norm_locale(&l)) {
                v.push((l.clone(), format!("{l} ({suffix})")));
            }
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v.dedup_by(|a, b| norm_locale(&a.0) == norm_locale(&b.0));
    v
}

/// PipeWire nodes via `wpctl status` (id, name). Default one is starred in the output.
fn wpctl(section: &str) -> Vec<(String, String)> {
    let text = out("wpctl", &["status"]);
    let mut inside = false;
    let mut res = vec![];
    for l in text.lines() {
        let t = l.trim_start_matches(|c: char| c == '│' || c == '├' || c == '└' || c == '─' || c.is_whitespace());
        if t.ends_with(':') && !t.starts_with(|c: char| c.is_ascii_digit() || c == '*') {
            inside = t.trim_end_matches(':') == section;
            continue;
        }
        if !inside {
            continue;
        }
        let t = t.trim_start_matches('*').trim();
        if let Some((id, rest)) = t.split_once('.') {
            if id.trim().chars().all(|c| c.is_ascii_digit()) && !id.trim().is_empty() {
                let name = rest.split('[').next().unwrap_or("").trim().to_string();
                res.push((id.trim().to_string(), name));
            }
        }
    }
    res
}

/// PipeWire nodes of a `pw-dump` by their class: (node.name, description)
fn nodes(dump: &str, class: &str) -> Vec<(String, String)> {
    let all: Vec<serde_json::Value> = serde_json::from_str(dump).unwrap_or_default();
    // a smart filter (the equalizer) stands before a device and is not one to choose
    let props = all.iter().map(|n| &n["info"]["props"]).filter(|p| p["media.class"] == class && p["filter.smart"].is_null());
    props.filter_map(|p| {
        let name = p["node.name"].as_str()?;
        Some((name.to_string(), p["node.description"].as_str().unwrap_or(name).to_string()))
    }).collect()
}

/// Query `kvarts-wmd` over `wm.sock` for the current `Event::Outputs` JSON payload.
pub(crate) fn wm_outputs_json() -> Option<serde_json::Value> {
    use std::{
        io::{BufReader, Write},
        os::unix::net::UnixStream,
        time::Duration,
    };
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    let path = std::path::PathBuf::from(dir).join("kvarts/wm.sock");
    let mut s = UnixStream::connect(&path).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    s.write_all(b"{\"cmd\":\"outputs\"}\n").ok()?;
    outputs_event(BufReader::new(s))
}

/// the `outputs` event among the lines of wm.sock (events are tagged by `type`, see kvarts-proto)
fn outputs_event(mut reader: impl std::io::BufRead) -> Option<serde_json::Value> {
    let mut line = String::new();
    for _ in 0..32 {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let Ok(j) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        if j["type"].as_str() == Some("outputs") {
            return Some(j);
        }
    }
    None
}

fn outputs() -> Vec<(String, String)> {
    let Some(j) = wm_outputs_json() else { return vec![] };
    j["outputs"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|o| {
                    let n = o["name"].as_str()?;
                    let mode_id = o["mode"].as_str().unwrap_or("");
                    let cur = o["modes"]
                        .as_array()
                        .and_then(|ms| ms.iter().find(|m| m["id"].as_str() == Some(mode_id)).or_else(|| ms.first()));
                    let label = match cur {
                        Some(m) => format!("{n} · {}×{}", m["w"], m["h"]),
                        None => n.to_string(),
                    };
                    Some((n.to_string(), label))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn wifi() -> Vec<(String, String)> {
    let mut seen = vec![];
    for l in out("nmcli", &["-t", "-f", "SSID,SIGNAL,SECURITY", "dev", "wifi", "list"]).lines() {
        let p: Vec<&str> = l.rsplitn(3, ':').collect(); // security, signal, ssid (ssid may hold ':')
        if p.len() == 3 && !p[2].is_empty() && !seen.iter().any(|(s, _): &(String, String)| s == p[2]) {
            let lock = if p[0].is_empty() { "" } else { " 🔒" };
            seen.push((p[2].replace("\\:", ":"), format!("{} · {}%{lock}", p[2].replace("\\:", ":"), p[1])));
        }
    }
    seen
}

fn bluetooth() -> Vec<(String, String)> {
    out("bluetoothctl", &["devices"])
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            it.next()?;
            Some((it.next()?.to_string(), it.next()?.to_string()))
        })
        .collect()
}

/// Parse XKB layouts and variants from `/usr/share/X11/xkb/rules/evdev.lst`.
/// Base layouts become `(code, label)`; variants become `(code:variant, label)`.
fn parse_evdev_lst(text: &str) -> Vec<(String, String)> {
    let mut section = "";
    let mut base: Vec<(String, String)> = vec![];
    let mut variants: Vec<(String, String)> = vec![];
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(sec) = line.strip_prefix("! ") {
            section = sec.trim();
            continue;
        }
        let Some((code, rest)) = line.split_once(char::is_whitespace) else { continue };
        let desc = rest.trim();
        if code.is_empty() || desc.is_empty() {
            continue;
        }
        match section {
            "layout" => base.push((code.to_string(), desc.to_string())),
            "variant" => {
                if let Some((parent, label)) = desc.split_once(':') {
                    let parent = parent.trim();
                    let label = label.trim();
                    if !parent.is_empty() && !label.is_empty() {
                        variants.push((format!("{parent}:{code}"), label.to_string()));
                    }
                }
            }
            _ => {}
        }
    }
    base.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    variants.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    base.extend(variants);
    base
}

fn layouts() -> Vec<(String, String)> {
    for path in ["/usr/share/X11/xkb/rules/evdev.lst", "/usr/share/X11/xkb/rules/base.lst"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            let parsed = parse_evdev_lst(&text);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    [("us", "English (US)"), ("ru", "Русский"), ("ua", "Українська"), ("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("pl", "Polski"), ("gb", "English (UK)"), ("it", "Italiano"), ("cz", "Čeština"), ("tr", "Türkçe"), ("jp", "日本語")]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}
fn data_home() -> std::path::PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(Into::into).unwrap_or_else(|| home().join(".local/share"))
}
fn data_dirs(sub: &str) -> Vec<std::path::PathBuf> {
    let mut v = vec![data_home().join(sub)];
    let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    v.extend(sys.split(':').filter(|d| !d.is_empty()).map(|d| std::path::PathBuf::from(d).join(sub)));
    v
}
/// sub-folders of `dirs` that pass `keep`, first one of a name wins; label from `label`
fn scan(dirs: &[std::path::PathBuf], keep: &dyn Fn(&std::path::Path) -> bool, label: &dyn Fn(&std::path::Path, &str) -> String) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut es: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        es.sort();
        for p in es {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
            if !p.is_dir() || v.iter().any(|(n, _)| *n == name) || !keep(&p) {
                continue;
            }
            let l = label(&p, &name);
            v.push((name, l));
        }
    }
    v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    v
}
/// `Name=` of a freedesktop index.theme
fn index_name(p: &std::path::Path, fallback: &str) -> String {
    std::fs::read_to_string(p.join("index.theme"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("Name=").map(|n| n.trim().to_string())))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// whether KDE's Breeze window decoration plugin is installed on this machine
pub(crate) fn breeze_decoration_available() -> bool {
    for base in ["/usr/lib/qt6/plugins", "/usr/lib64/qt6/plugins", "/usr/lib/x86_64-linux-gnu/qt6/plugins"] {
        for dir in ["org.kde.kdecoration3", "org.kde.kdecoration2"] {
            if std::path::Path::new(base).join(dir).join("org.kde.breeze.so").exists() {
                return true;
            }
        }
    }
    false
}

/// window frame styles (`decorations/<style>/Frame.qml`) + KWin's Breeze (when installed) + no frame
fn decorations() -> Vec<(String, String)> {
    let lang = crate::i18n::current().lang.clone();
    let mut dirs = vec![home().join(".config/kvarts/decorations")];
    dirs.extend(data_dirs("kvarts/decorations"));
    let runs = |p: &std::path::Path| crate::manifest::Manifest::read(p).is_none_or(|m| m.problem("decorations").is_none());
    let mut v = scan(&dirs, &|p| p.join("Frame.qml").exists() && runs(p), &|p, n| {
        crate::manifest::Manifest::read(p).map(|m| m.name.get(&lang)).filter(|s| !s.is_empty()).unwrap_or_else(|| n.to_string())
    });
    // the default style first
    if let Some(i) = v.iter().position(|(n, _)| n == "kvarts") {
        let k = v.remove(i);
        v.insert(0, k);
    }
    if breeze_decoration_available() {
        v.push(("breeze".into(), "Breeze (KDE)".into()));
    }
    v.push(("none".into(), crate::i18n::tr("No frame")));
    v
}

/// icon themes (have icon directories) or cursor themes (have `cursors/`)
fn icon_themes(cursors: bool) -> Vec<(String, String)> {
    let mut dirs = vec![home().join(".icons")];
    dirs.extend(data_dirs("icons"));
    scan(
        &dirs,
        &|p| {
            if cursors {
                p.join("cursors").is_dir()
            } else {
                std::fs::read_to_string(p.join("index.theme")).map(|t| t.lines().any(|l| l.starts_with("Directories=") && l.len() > 12)).unwrap_or(false)
                    && p.file_name().is_some_and(crate::packages::icon_theme_shown)
            }
        },
        &|p, n| index_name(p, n),
    )
}

fn sound_themes() -> Vec<(String, String)> {
    scan(&data_dirs("sounds"), &|p| p.join("index.theme").exists(), &|p, n| index_name(p, n))
}

/// Qt widget styles: plugins in the Qt style dir, plus Fusion (built in)
fn qt_styles() -> Vec<(String, String)> {
    let mut v = vec![("Fusion".to_string(), "Fusion".to_string())];
    let own = home().join(".local/lib/kvarts/plugins/styles").to_string_lossy().into_owned();
    for d in [own.as_str(), "/usr/lib/qt6/plugins/styles", "/usr/lib64/qt6/plugins/styles", "/usr/lib/x86_64-linux-gnu/qt6/plugins/styles"] {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(stem) = n.strip_suffix(".so") else { continue };
            let stem = stem.trim_start_matches("lib").trim_end_matches('6');
            let (id, label) = match stem {
                "breeze" => ("Breeze", "Breeze"),
                "kvantum" => ("kvantum", "Kvantum"),
                "oxygen" => ("Oxygen", "Oxygen"),
                "kvartsui" => ("KvartsUI", "Kvarts"),
                other => (other, other),
            };
            if !v.iter().any(|(i, _)| i == id) {
                v.push((id.to_string(), label.to_string()));
            }
        }
    }
    v
}

fn gtk_themes() -> Vec<(String, String)> {
    let mut dirs = vec![home().join(".themes")];
    dirs.extend(data_dirs("themes"));
    scan(&dirs, &|p| p.join("gtk-3.0").is_dir() || p.join("gtk-4.0").is_dir(), &|_, n| n.to_string())
}

fn kvantum() -> Vec<(String, String)> {
    let mut dirs = vec![home().join(".config/Kvantum")];
    dirs.extend(data_dirs("Kvantum"));
    scan(&dirs, &|p| std::fs::read_dir(p).map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x == "kvconfig"))).unwrap_or(false), &|_, n| n.to_string())
}

/// a group of KWin's own effects (one is on at a time) + "none", and, for window open/close, the
/// scripted effects the user installed (~/.local/share/kwin/effects)
fn kwin_effects(builtin: &[(&str, &str)], with_user: bool) -> Vec<(String, String)> {
    let none = crate::i18n::tr("None");
    let mut v = vec![("none".to_string(), none.to_string())];
    v.extend(builtin.iter().map(|(a, b)| (a.to_string(), crate::i18n::tr(b))));
    if with_user {
        let Ok(rd) = std::fs::read_dir(data_home().join("kwin/effects")) else { return v };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            // ours, not for opening and closing (kwin/stretch)
            if id == "kvartsstretch" {
                continue;
            }
            let name = std::fs::read_to_string(e.path().join("metadata.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|j| j["KPlugin"]["Name"].as_str().map(str::to_owned))
                .unwrap_or_else(|| id.clone());
            v.push((id, format!("{name} ★")));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_are_found_by_the_event_type() {
        let lines = "{\"type\":\"snapshot\",\"windows\":[]}\n{\"type\":\"outputs\",\"outputs\":[{\"name\":\"DP-1\"}]}\n";
        let j = outputs_event(lines.as_bytes()).expect("outputs event");
        assert_eq!(j["outputs"][0]["name"], "DP-1");
    }

    #[test]
    fn audio_devices_by_name() {
        let dump = r#"[{"id":1},{"info":{"props":{"media.class":"Audio/Sink","node.name":"a","node.description":"Speakers"}}},
            {"info":{"props":{"media.class":"Audio/Source","node.name":"m"}}}]"#;
        assert_eq!(nodes(dump, "Audio/Sink"), [("a".to_string(), "Speakers".to_string())]);
        assert_eq!(nodes(dump, "Audio/Source"), [("m".to_string(), "m".to_string())]);
        assert!(nodes("", "Audio/Sink").is_empty());
    }

    #[test]
    fn locale_gen_parses_commented_and_active_utf8_locales() {
        let sample = "# Configuration\n#ru_RU.UTF-8 UTF-8\nen_US.UTF-8 UTF-8\n#C.UTF-8 UTF-8\n#de_DE ISO-8859-1\n#uk_UA.UTF-8 UTF-8\n";
        assert_eq!(locale_gen_entries(sample), vec!["en_US.UTF-8", "ru_RU.UTF-8", "uk_UA.UTF-8"]);
        assert_eq!(norm_locale("en_US.utf8"), norm_locale("en_US.UTF-8"));
    }

    #[test]
    fn parse_evdev_lst_reads_layouts_and_variants() {
        let sample = "! model\n  pc105  Generic\n! layout\n  ru  Russian\n  us  English (US)\n  by  Belarusian\n! variant\n  colemak  us: English (Colemak)\n  typewriter  ru: Russian (typewriter)\n! option\n  caps:none  Disabled\n";
        let got = parse_evdev_lst(sample);
        assert_eq!(
            got,
            vec![
                ("by".into(), "Belarusian".into()),
                ("us".into(), "English (US)".into()),
                ("ru".into(), "Russian".into()),
                ("us:colemak".into(), "English (Colemak)".into()),
                ("ru:typewriter".into(), "Russian (typewriter)".into()),
            ]
        );
    }
}
