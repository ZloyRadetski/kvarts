//! XDG Desktop Portal backend (`org.freedesktop.impl.portal.Settings`, v2) served by `kvarts-configd`.
//!
//! Bus name: `org.freedesktop.impl.portal.desktop.kvarts.settings`
//! Object path: `/org/freedesktop/portal/desktop`
//! Exposes `org.freedesktop.appearance`: `color-scheme`, `accent-color`, `contrast`,
//! and emits `SettingChanged` whenever the active theme or palette changes.

use crate::Core;
use kvarts_proto::ConfigEvent;
use std::{collections::HashMap, sync::Arc};
use zbus::{
    object_server::SignalEmitter,
    zvariant::{OwnedValue, Value},
};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.kvarts.settings";
pub const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
const NS_APPEARANCE: &str = "org.freedesktop.appearance";

#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    /// 1 = prefer dark, 2 = prefer light (XDG portal spec)
    pub color_scheme: u32,
    /// linear sRGB 0.0..=1.0
    pub accent: (f64, f64, f64),
    /// 0 = normal, 1 = high
    pub contrast: u32,
}

fn parse_hex_rgb(hex: &str) -> Option<(f64, f64, f64)> {
    let s = hex.trim().strip_prefix('#')?;
    let rgb = match s.len() {
        6 => s,
        8 => &s[2..8], // #AARRGGBB
        _ => return None,
    };
    let r = u8::from_str_radix(&rgb[0..2], 16).ok()? as f64 / 255.0;
    let g = u8::from_str_radix(&rgb[2..4], 16).ok()? as f64 / 255.0;
    let b = u8::from_str_radix(&rgb[4..6], 16).ok()? as f64 / 255.0;
    Some((r, g, b))
}

fn is_dark(hex: &str) -> bool {
    let Some((r, g, b)) = parse_hex_rgb(hex) else { return true };
    // Rec. 709 perceived luminance
    (0.2126 * r + 0.7152 * g + 0.0722 * b) < 0.5
}

pub fn appearance_of(core: &Core) -> Appearance {
    let st = core.store.lock().unwrap();
    let theme = core.installed().themes.resolve(&st);
    let paper = theme.color("paper");
    let accent = parse_hex_rgb(theme.color("accent")).unwrap_or((0.5, 0.5, 0.5));
    Appearance {
        color_scheme: if is_dark(paper) { 1 } else { 2 },
        accent,
        contrast: 0,
    }
}

fn namespace_matches(patterns: &[String], ns: &str) -> bool {
    if patterns.is_empty() {
        return true;
    }
    patterns.iter().any(|p| {
        if p.is_empty() || p == "*" || p == ns {
            return true;
        }
        if let Some(prefix) = p.strip_suffix('*') {
            return ns.starts_with(prefix);
        }
        false
    })
}

fn appearance_map(a: &Appearance) -> HashMap<String, OwnedValue> {
    let mut m = HashMap::new();
    if let Ok(v) = OwnedValue::try_from(Value::from(a.color_scheme)) {
        m.insert("color-scheme".into(), v);
    }
    if let Ok(v) = OwnedValue::try_from(Value::from(a.accent)) {
        m.insert("accent-color".into(), v);
    }
    if let Ok(v) = OwnedValue::try_from(Value::from(a.contrast)) {
        m.insert("contrast".into(), v);
    }
    m
}

struct SettingsPortal {
    core: Arc<Core>,
}

impl SettingsPortal {
    fn read_key(&self, namespace: &str, key: &str) -> zbus::fdo::Result<OwnedValue> {
        if namespace != NS_APPEARANCE {
            return Err(zbus::fdo::Error::Failed(format!("unknown namespace: {namespace}")));
        }
        let a = appearance_of(&self.core);
        let val = match key {
            "color-scheme" => Value::from(a.color_scheme),
            "accent-color" => Value::from(a.accent),
            "contrast" => Value::from(a.contrast),
            _ => return Err(zbus::fdo::Error::Failed(format!("unknown key: {key}"))),
        };
        OwnedValue::try_from(val).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl SettingsPortal {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    fn read_all(&self, namespaces: Vec<String>) -> HashMap<String, HashMap<String, OwnedValue>> {
        let mut out = HashMap::new();
        if namespace_matches(&namespaces, NS_APPEARANCE) {
            out.insert(NS_APPEARANCE.into(), appearance_map(&appearance_of(&self.core)));
        }
        out
    }

    fn read(&self, namespace: &str, key: &str) -> zbus::fdo::Result<OwnedValue> {
        self.read_key(namespace, key)
    }

    fn read_one(&self, namespace: &str, key: &str) -> zbus::fdo::Result<OwnedValue> {
        self.read_key(namespace, key)
    }

    #[zbus(signal)]
    async fn setting_changed(emitter: &SignalEmitter<'_>, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;
}

pub fn spawn(core: Arc<Core>) {
    tokio::spawn(async move {
        let Ok(conn) = zbus::Connection::session().await else {
            eprintln!("kvarts-configd: settings portal: no session D-Bus");
            return;
        };
        if let Err(e) = conn.object_server().at(OBJECT_PATH, SettingsPortal { core: core.clone() }).await {
            eprintln!("kvarts-configd: settings portal object: {e}");
            return;
        }
        if let Err(e) = conn.request_name(BUS_NAME).await {
            eprintln!("kvarts-configd: settings portal name {BUS_NAME}: {e}");
            return;
        }
        eprintln!("kvarts-configd: serving {BUS_NAME}");

        let mut last = appearance_of(&core);
        let mut rx = core.events.subscribe();
        loop {
            match rx.recv().await {
                Ok(ConfigEvent::Snapshot { .. }) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    let now = appearance_of(&core);
                    if now == last {
                        continue;
                    }
                    let Ok(iface_ref) = conn.object_server().interface::<_, SettingsPortal>(OBJECT_PATH).await else {
                        continue;
                    };
                    let emitter = iface_ref.signal_emitter();
                    if now.color_scheme != last.color_scheme {
                        let _ = SettingsPortal::setting_changed(emitter, NS_APPEARANCE, "color-scheme", Value::from(now.color_scheme)).await;
                    }
                    if now.accent != last.accent {
                        let _ = SettingsPortal::setting_changed(emitter, NS_APPEARANCE, "accent-color", Value::from(now.accent)).await;
                    }
                    if now.contrast != last.contrast {
                        let _ = SettingsPortal::setting_changed(emitter, NS_APPEARANCE, "contrast", Value::from(now.contrast)).await;
                    }
                    last = now;
                }
                Ok(ConfigEvent::Preview(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_detects_dark_vs_light() {
        let (r, g, b) = parse_hex_rgb("#ff8000").unwrap();
        assert!((r - 1.0).abs() < 1e-6 && (g - 128.0 / 255.0).abs() < 1e-6 && b.abs() < 1e-6);
        assert!(parse_hex_rgb("#8000ff00").is_some());
        assert!(parse_hex_rgb("bad").is_none());
        assert!(is_dark("#1f1f21"));
        assert!(!is_dark("#f5f1ea"));
    }

    #[test]
    fn namespace_glob_matching() {
        assert!(namespace_matches(&[], NS_APPEARANCE));
        assert!(namespace_matches(&["".into()], NS_APPEARANCE));
        assert!(namespace_matches(&["*".into()], NS_APPEARANCE));
        assert!(namespace_matches(&["org.freedesktop.*".into()], NS_APPEARANCE));
        assert!(namespace_matches(&[NS_APPEARANCE.into()], NS_APPEARANCE));
        assert!(!namespace_matches(&["org.gnome.desktop.*".into()], NS_APPEARANCE));
    }
}
