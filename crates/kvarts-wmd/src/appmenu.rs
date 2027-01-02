//! Global application menu (`com.canonical.AppMenu.Registrar` + `com.canonical.dbusmenu`).
//!
//! Two discovery sources work together:
//! 1. Wayland/KWin: KWin's `org_kde_kwin_appmenu_manager` populates `Window::menu_service` and
//!    `Window::menu_path` directly via `kvarts-wm`.
//! 2. D-Bus Registrar (`com.canonical.AppMenu.Registrar` at `/com/canonical/AppMenu/Registrar`):
//!    X11 / GTK (`appmenu-gtk-module`) / Electron apps register their menu object path here; we map
//!    each registered sender to its PID via `org.freedesktop.DBus.GetConnectionUnixProcessID` so
//!    we can match it to the active window even without an X11 window id.
//!
//! All calls to external applications are strictly time-bounded (1.5 s) and capped in size/depth so
//! a hung application can never stall `kvarts-wmd`.
use crate::Shared;
use kvarts_proto::{AppMenuItem, Event};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use zbus::{
    interface,
    message::Header,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    Connection,
};

const CALL_TIMEOUT: Duration = Duration::from_millis(1500);
const MAX_ITEMS: usize = 256;
const MAX_DEPTH: usize = 4;
const MAX_LABEL: usize = 120;
const MAX_REGISTERED: usize = 512;

/// (id, properties, children) as returned by `com.canonical.dbusmenu.GetLayout`
type RawLayout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

#[derive(Default)]
struct Registry {
    /// X11 windowId -> (service, path, optional Unix PID)
    by_xid: HashMap<u32, (String, String, Option<u32>)>,
    /// Unix PID -> (service, path)
    by_pid: HashMap<u32, (String, String)>,
}

static REG: std::sync::LazyLock<Mutex<Registry>> = std::sync::LazyLock::new(Default::default);

struct Registrar {
    conn: Connection,
}

#[interface(name = "com.canonical.AppMenu.Registrar")]
impl Registrar {
    async fn register_window(&self, #[zbus(header)] hdr: Header<'_>, window_id: u32, menu_object_path: OwnedObjectPath) {
        let Some(sender) = hdr.sender().map(|s| s.to_string()) else { return };
        let path = menu_object_path.as_str().to_string();
        if path.is_empty() {
            return;
        }
        let pid = pid_of_sender(&self.conn, &sender).await;
        let mut r = REG.lock().unwrap_or_else(|e| e.into_inner());
        if r.by_xid.len() >= MAX_REGISTERED && !r.by_xid.contains_key(&window_id) {
            // drop one arbitrary stale entry so a buggy client cannot grow the map unboundedly
            if let Some(&victim) = r.by_xid.keys().next() {
                r.by_xid.remove(&victim);
            }
        }
        r.by_xid.insert(window_id, (sender.clone(), path.clone(), pid));
        if let Some(p) = pid {
            r.by_pid.insert(p, (sender, path));
        }
    }

    async fn unregister_window(&self, window_id: u32) {
        let mut r = REG.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, Some(pid))) = r.by_xid.remove(&window_id) {
            // Multi-window apps share a PID: keep/re-point `by_pid` if another window of the same PID remains.
            if let Some((svc, path)) = r.by_xid.values().find(|(_, _, p)| *p == Some(pid)).map(|(s, p, _)| (s.clone(), p.clone())) {
                r.by_pid.insert(pid, (svc, path));
            } else {
                r.by_pid.remove(&pid);
            }
        }
    }

    async fn get_menu_for_window(&self, window_id: u32) -> (String, OwnedObjectPath) {
        let r = REG.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((svc, path, _)) = r.by_xid.get(&window_id) {
            if let Ok(op) = OwnedObjectPath::try_from(path.as_str()) {
                return (svc.clone(), op);
            }
        }
        (String::new(), OwnedObjectPath::try_from("/").unwrap())
    }
}

/// Drop stale Registrar entries when the last window of `pid` closes.
pub fn forget_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    let mut r = REG.lock().unwrap_or_else(|e| e.into_inner());
    r.by_pid.remove(&pid);
    r.by_xid.retain(|_, (_, _, p)| *p != Some(pid));
}

async fn pid_of_sender(conn: &Connection, sender: &str) -> Option<u32> {
    let m = tokio::time::timeout(
        Duration::from_millis(500),
        conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetConnectionUnixProcessID", &(sender,)),
    )
    .await
    .ok()?
    .ok()?;
    m.body().deserialize::<u32>().ok()
}

/// Start serving `com.canonical.AppMenu.Registrar` on the session bus (best effort: if another
/// registrar already owns the name, Wayland KWin menu coordinates still work).
pub fn spawn(conn: Connection) {
    tokio::spawn(async move {
        if let Err(e) = conn.object_server().at("/com/canonical/AppMenu/Registrar", Registrar { conn: conn.clone() }).await {
            eprintln!("kvarts-wmd: appmenu object: {e}");
            return;
        }
        if let Err(e) = conn.request_name("com.canonical.AppMenu.Registrar").await {
            eprintln!("kvarts-wmd: appmenu registrar name not acquired ({e}); Wayland menu coordinates still active");
        }
    });
}

/// Resolve `(window_id, service, path)` for `requested_window` (or the currently active window when empty).
fn target_for(sh: &Shared, requested_window: &str) -> (String, Option<(String, String)>) {
    let st = sh.state.lock().unwrap();
    let target_id = if requested_window.is_empty() { st.active.clone() } else { requested_window.to_string() };
    let Some(w) = st.windows.iter().find(|w| w.id == target_id) else {
        return (target_id, None);
    };
    if !w.menu_service.is_empty() && !w.menu_path.is_empty() {
        return (target_id, Some((w.menu_service.clone(), w.menu_path.clone())));
    }
    if w.pid > 0 {
        let r = REG.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(target) = r.by_pid.get(&w.pid) {
            return (target_id, Some(target.clone()));
        }
    }
    (target_id, None)
}

/// Clean Qt/GTK mnemonic markers (`&File` → `File`, `&&` → `&`, `_File` → `File`, `__` → `_`) and cap length.
pub fn clean_label(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(MAX_LABEL * 2));
    let mut chars = raw.chars().peekable();
    let mut count = 0usize;
    while let Some(c) = chars.next() {
        if c == '&' || c == '_' {
            if let Some(&next) = chars.peek() {
                if next == c {
                    out.push(c);
                    chars.next();
                    count += 1;
                    if count >= MAX_LABEL {
                        break;
                    }
                    continue;
                }
                // drop single mnemonic marker before an accelerator letter
                if next.is_alphanumeric() {
                    continue;
                }
            }
        }
        out.push(if c.is_control() { ' ' } else { c });
        count += 1;
        if count >= MAX_LABEL {
            break;
        }
    }
    out.trim().to_string()
}

fn prop_str(props: &HashMap<String, OwnedValue>, key: &str) -> String {
    props.get(key).and_then(|v| <&str>::try_from(v).ok()).map(str::to_string).unwrap_or_default()
}

fn prop_bool(props: &HashMap<String, OwnedValue>, key: &str, default: bool) -> bool {
    props.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(default)
}

fn prop_shortcut(props: &HashMap<String, OwnedValue>) -> String {
    let Some(v) = props.get("shortcut") else { return String::new() };
    // com.canonical.dbusmenu encodes shortcut as `aas` (array of key-chord arrays)
    let Ok(outer) = Vec::<Vec<String>>::try_from(v.clone()) else { return String::new() };
    outer.first().map(|chord| chord.join("+")).unwrap_or_default()
}

fn parse_node(node: &RawLayout, depth: usize, left: &mut usize) -> Option<AppMenuItem> {
    if depth > MAX_DEPTH || *left == 0 {
        return None;
    }
    let (id, props, raw_children) = node;
    if !prop_bool(props, "visible", true) {
        return None;
    }
    *left -= 1;
    let separator = prop_str(props, "type") == "separator";
    let label = if separator { String::new() } else { clean_label(&prop_str(props, "label")) };
    let enabled = prop_bool(props, "enabled", true);
    let icon = prop_str(props, "icon-name");
    let shortcut = prop_shortcut(props);
    let children_display = prop_str(props, "children-display");
    let mut children = Vec::new();
    for child_val in raw_children {
        if *left == 0 {
            break;
        }
        if let Ok(raw) = RawLayout::try_from(child_val.clone()) {
            if let Some(item) = parse_node(&raw, depth + 1, left) {
                children.push(item);
            }
        }
    }
    let has_children = children_display == "submenu" || !children.is_empty();
    if !separator && label.is_empty() && children.is_empty() {
        return None;
    }
    Some(AppMenuItem { id: *id, label, enabled, separator, icon, shortcut, has_children, children })
}

async fn get_layout(conn: &Connection, service: &str, path: &str, parent_id: i32, depth: i32) -> Vec<AppMenuItem> {
    let props: Vec<&str> = vec!["label", "enabled", "visible", "type", "icon-name", "shortcut", "children-display"];
    let body = (parent_id, depth, props);
    let call = conn.call_method(Some(service), path, Some("com.canonical.dbusmenu"), "GetLayout", &body);
    let Ok(Ok(msg)) = tokio::time::timeout(CALL_TIMEOUT, call).await else {
        return Vec::new();
    };
    let Ok((_, root)) = msg.body().deserialize::<(u32, RawLayout)>() else {
        return Vec::new();
    };
    let mut left = MAX_ITEMS;
    let mut out = Vec::new();
    for child_val in &root.2 {
        if left == 0 {
            break;
        }
        if let Ok(raw) = RawLayout::try_from(child_val.clone()) {
            if let Some(item) = parse_node(&raw, 1, &mut left) {
                out.push(item);
            }
        }
    }
    out
}

/// Fetch top-level menu bar items (depth 2: bar + first-level dropdown items) for the active window.
pub fn refresh(conn: Connection, sh: Arc<Shared>) {
    tokio::spawn(async move {
        let (window, target) = target_for(&sh, "");
        let items = match target {
            Some((svc, path)) => get_layout(&conn, &svc, &path, 0, 2).await,
            None => Vec::new(),
        };
        let _ = sh.events.send(Event::AppMenu { window, items });
    });
}

/// Ask the application to populate submenu `parent` (`AboutToShow`) and send back its items.
pub fn expand(conn: Connection, sh: Arc<Shared>, window: String, parent: i32) {
    tokio::spawn(async move {
        let (win_id, Some((svc, path))) = target_for(&sh, &window) else { return };
        let _ = tokio::time::timeout(
            CALL_TIMEOUT,
            conn.call_method(Some(svc.as_str()), path.as_str(), Some("com.canonical.dbusmenu"), "AboutToShow", &(parent,)),
        )
        .await;
        let items = get_layout(&conn, &svc, &path, parent, 2).await;
        let _ = sh.events.send(Event::AppMenuSub { window: win_id, parent, items });
    });
}

/// Send a `clicked` event to item `id` of `window`'s global menu.
pub fn trigger(conn: Connection, sh: Arc<Shared>, window: String, id: i32) {
    tokio::spawn(async move {
        let (_, Some((svc, path))) = target_for(&sh, &window) else { return };
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        let _ = tokio::time::timeout(
            CALL_TIMEOUT,
            conn.call_method(Some(svc.as_str()), path.as_str(), Some("com.canonical.dbusmenu"), "Event", &(id, "clicked", Value::I32(0), ts)),
        )
        .await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_qt_and_gtk_mnemonics() {
        assert_eq!(clean_label("&File"), "File");
        assert_eq!(clean_label("_Edit"), "Edit");
        assert_eq!(clean_label("Search && Replace"), "Search & Replace");
        assert_eq!(clean_label("foo__bar"), "foo_bar");
        assert_eq!(clean_label("Line\nBreak"), "Line Break");
        assert_eq!(clean_label(&"a".repeat(200)).len(), MAX_LABEL);
    }

    #[test]
    fn parses_dbusmenu_variant_layout_with_children_and_shortcut() {
        let mut child_props: HashMap<String, OwnedValue> = HashMap::new();
        child_props.insert("label".into(), OwnedValue::try_from(Value::from("_Quit")).unwrap());
        child_props.insert("enabled".into(), OwnedValue::from(true));
        child_props.insert("visible".into(), OwnedValue::from(true));
        child_props.insert(
            "shortcut".into(),
            OwnedValue::try_from(Value::from(vec![vec!["Control".to_string(), "Q".to_string()]])).unwrap(),
        );
        let child_tuple: RawLayout = (42, child_props, Vec::new());
        let child_val = OwnedValue::try_from(Value::from(child_tuple)).unwrap();

        let mut hidden_props: HashMap<String, OwnedValue> = HashMap::new();
        hidden_props.insert("label".into(), OwnedValue::try_from(Value::from("Hidden")).unwrap());
        hidden_props.insert("visible".into(), OwnedValue::from(false));
        let hidden_val = OwnedValue::try_from(Value::from((99i32, hidden_props, Vec::<OwnedValue>::new()))).unwrap();

        let mut file_props: HashMap<String, OwnedValue> = HashMap::new();
        file_props.insert("label".into(), OwnedValue::try_from(Value::from("&File")).unwrap());
        file_props.insert("children-display".into(), OwnedValue::try_from(Value::from("submenu")).unwrap());
        let file_node: RawLayout = (1, file_props, vec![child_val, hidden_val]);

        let mut left = MAX_ITEMS;
        let parsed = parse_node(&file_node, 1, &mut left).expect("should parse File menu");
        assert_eq!(parsed.id, 1);
        assert_eq!(parsed.label, "File");
        assert!(parsed.has_children);
        assert_eq!(parsed.children.len(), 1);
        assert_eq!(parsed.children[0].id, 42);
        assert_eq!(parsed.children[0].label, "Quit");
        assert_eq!(parsed.children[0].shortcut, "Control+Q");
    }
}
