//! What the packages in use declared, per slot: the input of `kvarts_ipc::grants`.
use crate::manifest::Manifest;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};

/// `values` = configd's effective settings (with `slots` and `screens`)
pub fn of(values: &Json) -> BTreeMap<String, BTreeSet<String>> {
    let declared = |kind: &str, id: &str| -> Vec<String> {
        crate::packages::list(kind).into_iter().find(|(i, _, _)| i == id).and_then(|(_, dir, _)| Manifest::read(&dir)).map(|m| m.permissions).unwrap_or_default()
    };
    // the choice everywhere and on each monitor
    let chosen = |slot: &str| -> BTreeSet<String> {
        let screens = values["screens"].as_object().into_iter().flatten().map(|(_, s)| &s["values"]);
        std::iter::once(values).chain(screens).filter_map(|v| v["slots"][slot]["package"].as_str()).map(str::to_string).collect()
    };
    let mut out = BTreeMap::new();
    for (slot, kind) in [("panel", "panels"), ("launcher", "launchers"), ("notifications", "notifications"), ("osd", "osd"), ("polkit", "polkit"), ("session-menu", "session-menu"), ("clipboard", "clipboard"), ("shelf", "shelves"), ("overview", "overview"), ("recorder", "recorder"), ("shortcuts", "shortcuts"), ("file-picker", "file-pickers")] {
        let mut have: BTreeSet<String> = chosen(slot).iter().flat_map(|id| declared(kind, id)).collect();
        if slot == "panel" {
            // parts live in the panel's process
            have.extend(crate::packages::list("panel-parts").into_iter().flat_map(|(id, _, _)| declared("panel-parts", &id)));
        }
        out.insert(slot.to_string(), have);
    }
    // `launcher` also hosts `notifications` so notifications share its existing GL context (needed for ShaderEffect animations like `ink`)
    let notif_perms: Vec<String> = out.get("notifications").into_iter().flatten().cloned().collect();
    if let Some(lp) = out.get_mut("launcher") {
        lp.extend(notif_perms);
    }
    // `aux` hosts the lightweight software-rendered utility slots in one shared process
    let aux_perms: BTreeSet<String> = ["osd", "session-menu", "clipboard", "shelf", "overview", "recorder", "shortcuts", "file-picker"]
        .iter()
        .filter_map(|s| out.get(*s))
        .flatten()
        .cloned()
        .collect();
    out.insert("aux".to_string(), aux_perms);
    // widgets live in the wallpaper's process
    out.insert("wallpaper".to_string(), crate::packages::list("widgets").into_iter().flat_map(|(id, _, _)| declared("widgets", &id)).collect());
    // standalone extensions each run in their own unit `kvarts-ext@<id>.service` (slot key `ext:<id>`),
    // so every extension gets strictly its own declared permissions — never the union of other extensions
    for (id, dir, _) in crate::packages::list("extensions") {
        let perms: BTreeSet<String> = Manifest::read(&dir).map(|m| m.permissions.into_iter().collect()).unwrap_or_default();
        out.insert(format!("ext:{id}"), perms);
    }
    out
}
