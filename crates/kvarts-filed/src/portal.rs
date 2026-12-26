//! XDG Desktop Portal backend (`org.freedesktop.impl.portal.FileChooser`) served by `kvarts-filed`.
//!
//! Bus name: `org.freedesktop.impl.portal.desktop.kvarts`
//! Object path: `/org/freedesktop/portal/desktop`
//! Supports `OpenFile`, `SaveFile`, `SaveFiles`, and `org.freedesktop.impl.portal.Request.Close`.
use crate::{
    queue::{IncomingRequest, PickOutcome},
    thumbs, Core,
};
use kvarts_proto::{FileChoice, FileFilter, FileMode, PickState};
use std::{
    collections::HashMap,
    ffi::OsStr,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::Arc,
};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.kvarts";
pub const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";

type PortalFilter = (String, Vec<(u32, String)>);
type PortalChoice = (String, String, Vec<(String, String)>, String);

struct PortalRequest {
    core: Arc<Core>,
    req_id: u64,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl PortalRequest {
    async fn close(&self) {
        self.core.cancel_id(self.req_id);
    }
}

pub struct FileChooser {
    core: Arc<Core>,
}

impl FileChooser {
    pub fn new(core: Arc<Core>) -> Self {
        FileChooser { core }
    }

    async fn run_request(
        &self,
        conn: &zbus::Connection,
        handle: OwnedObjectPath,
        inc: IncomingRequest,
        portal_filters: HashMap<String, PortalFilter>,
        has_choices: bool,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let (req_id, rx) = self.core.enqueue_oneshot(inc);
        if req_id == 0 {
            return (2, HashMap::new());
        }
        let _ = conn.object_server().at(&handle, PortalRequest { core: self.core.clone(), req_id }).await;
        let outcome = rx.await.unwrap_or(PickOutcome {
            state: PickState::Cancel,
            paths: vec![],
            current_filter: String::new(),
            choices: HashMap::new(),
        });
        let _ = conn.object_server().remove::<PortalRequest, _>(&handle).await;

        match outcome.state {
            PickState::Accept => {
                let mut res: HashMap<String, OwnedValue> = HashMap::new();
                let uris: Vec<String> = outcome.paths.iter().map(|p| thumbs::file_uri(Path::new(p))).collect();
                if let Ok(v) = OwnedValue::try_from(Value::from(uris)) {
                    res.insert("uris".into(), v);
                }
                if let Some(pf) = portal_filters.get(&outcome.current_filter)
                    && let Ok(v) = OwnedValue::try_from(Value::from(pf.clone())) {
                        res.insert("current_filter".into(), v);
                    }
                if has_choices && !outcome.choices.is_empty() {
                    let pairs: Vec<(String, String)> = outcome.choices.into_iter().collect();
                    if let Ok(v) = OwnedValue::try_from(Value::from(pairs)) {
                        res.insert("choices".into(), v);
                    }
                }
                (0, res)
            }
            PickState::Cancel | PickState::Live => (1, HashMap::new()),
            PickState::Unavailable => (2, HashMap::new()),
        }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    #[allow(clippy::too_many_arguments)]
    async fn open_file(
        &self,
        handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(connection)] conn: &zbus::Connection,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let directory = opt_bool(&options, "directory");
        let multiple = opt_bool(&options, "multiple");
        let accept_label = opt_string(&options, "accept_label");
        let start = opt_path(&options, "current_folder");
        let (filters, current_filter, portal_filters) = parse_filters(&options);
        let choices = parse_choices(&options);
        let has_choices = !choices.is_empty();
        let mode = if directory { FileMode::Folder } else { FileMode::Open };
        let preset = infer_preset(mode, &filters, &current_filter);

        let inc = IncomingRequest {
            mode,
            preset,
            multiple,
            title,
            accept_label,
            start,
            current_name: String::new(),
            filters,
            current_filter,
            choices,
        };
        self.run_request(conn, handle, inc, portal_filters, has_choices).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn save_file(
        &self,
        handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(connection)] conn: &zbus::Connection,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let accept_label = opt_string(&options, "accept_label");
        let mut start = opt_path(&options, "current_folder");
        let mut current_name = opt_string(&options, "current_name");
        let current_file = opt_path(&options, "current_file");
        if !current_file.is_empty() {
            let p = Path::new(&current_file);
            if let Some(par) = p.parent() {
                start = par.display().to_string();
            }
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                current_name = name.to_string();
            }
        }
        let (filters, current_filter, portal_filters) = parse_filters(&options);
        let choices = parse_choices(&options);
        let has_choices = !choices.is_empty();
        let preset = infer_preset(FileMode::Save, &filters, &current_filter);

        let inc = IncomingRequest {
            mode: FileMode::Save,
            preset,
            multiple: false,
            title,
            accept_label,
            start,
            current_name,
            filters,
            current_filter,
            choices,
        };
        self.run_request(conn, handle, inc, portal_filters, has_choices).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn save_files(
        &self,
        handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(connection)] conn: &zbus::Connection,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let accept_label = opt_string(&options, "accept_label");
        let start = opt_path(&options, "current_folder");
        let choices = parse_choices(&options);
        let has_choices = !choices.is_empty();
        let names = opt_byte_paths(&options, "files");

        let inc = IncomingRequest {
            mode: FileMode::Folder,
            preset: "folder".into(),
            multiple: false,
            title,
            accept_label,
            start,
            current_name: String::new(),
            filters: vec![],
            current_filter: String::new(),
            choices,
        };

        let (req_id, rx) = self.core.enqueue_oneshot(inc);
        if req_id == 0 {
            return (2, HashMap::new());
        }
        let _ = conn.object_server().at(&handle, PortalRequest { core: self.core.clone(), req_id }).await;
        let outcome = rx.await.unwrap_or(PickOutcome {
            state: PickState::Cancel,
            paths: vec![],
            current_filter: String::new(),
            choices: HashMap::new(),
        });
        let _ = conn.object_server().remove::<PortalRequest, _>(&handle).await;

        match outcome.state {
            PickState::Accept => {
                let Some(dir) = outcome.paths.first() else { return (1, HashMap::new()) };
                let base = PathBuf::from(dir);
                let uris: Vec<String> = if names.is_empty() {
                    vec![thumbs::file_uri(&base)]
                } else {
                    names
                        .iter()
                        .filter_map(|n| Path::new(n).file_name())
                        .map(|fname| thumbs::file_uri(&base.join(fname)))
                        .collect()
                };
                let mut res: HashMap<String, OwnedValue> = HashMap::new();
                if let Ok(v) = OwnedValue::try_from(Value::from(uris)) {
                    res.insert("uris".into(), v);
                }
                if has_choices && !outcome.choices.is_empty() {
                    let pairs: Vec<(String, String)> = outcome.choices.into_iter().collect();
                    if let Ok(v) = OwnedValue::try_from(Value::from(pairs)) {
                        res.insert("choices".into(), v);
                    }
                }
                (0, res)
            }
            PickState::Cancel | PickState::Live => (1, HashMap::new()),
            PickState::Unavailable => (2, HashMap::new()),
        }
    }
}

/// Start serving `org.freedesktop.impl.portal.FileChooser` on the session D-Bus.
pub async fn serve(core: Arc<Core>) -> anyhow::Result<zbus::Connection> {
    let conn = zbus::connection::Builder::session()?
        .name(BUS_NAME)?
        .serve_at(OBJECT_PATH, FileChooser::new(core))?
        .build()
        .await?;
    eprintln!("kvarts-filed: serving XDG Portal FileChooser on {BUS_NAME}");
    Ok(conn)
}

fn opt_bool(opts: &HashMap<String, OwnedValue>, key: &str) -> bool {
    opts.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
}

fn opt_string(opts: &HashMap<String, OwnedValue>, key: &str) -> String {
    opts.get(key).and_then(|v| <&str>::try_from(v).ok()).map(str::to_string).unwrap_or_default()
}

fn bytes_to_path(mut bytes: Vec<u8>) -> String {
    if let Some(pos) = bytes.iter().position(|&b| b == 0) {
        bytes.truncate(pos);
    }
    OsStr::from_bytes(&bytes).to_string_lossy().into_owned()
}

fn opt_path(opts: &HashMap<String, OwnedValue>, key: &str) -> String {
    opts.get(key)
        .and_then(|v| Vec::<u8>::try_from(v.clone()).ok())
        .map(bytes_to_path)
        .unwrap_or_default()
}

fn opt_byte_paths(opts: &HashMap<String, OwnedValue>, key: &str) -> Vec<String> {
    opts.get(key)
        .and_then(|v| Vec::<Vec<u8>>::try_from(v.clone()).ok())
        .map(|list| list.into_iter().map(bytes_to_path).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default()
}

fn parse_filters(opts: &HashMap<String, OwnedValue>) -> (Vec<FileFilter>, String, HashMap<String, PortalFilter>) {
    let raw_list: Vec<PortalFilter> = opts
        .get("filters")
        .and_then(|v| Vec::<PortalFilter>::try_from(v.clone()).ok())
        .unwrap_or_default();
    let cur_raw: Option<PortalFilter> = opts.get("current_filter").and_then(|v| PortalFilter::try_from(v.clone()).ok());

    let mut out = Vec::new();
    let mut map = HashMap::new();
    let mut current_id = String::new();

    for (idx, pf) in raw_list.into_iter().enumerate() {
        let id = format!("pf_{idx}");
        if cur_raw.as_ref().is_some_and(|c| c == &pf) {
            current_id = id.clone();
        }
        let mut patterns = Vec::new();
        let mut mimes = Vec::new();
        for (kind, rule) in &pf.1 {
            if *kind == 0 {
                patterns.push(rule.clone());
            } else if *kind == 1 {
                mimes.push(rule.clone());
            }
        }
        out.push(FileFilter { id: id.clone(), label: pf.0.clone(), patterns, mimes });
        map.insert(id, pf);
    }

    if current_id.is_empty() {
        if let Some(pf) = cur_raw {
            let id = "pf_cur".to_string();
            let mut patterns = Vec::new();
            let mut mimes = Vec::new();
            for (kind, rule) in &pf.1 {
                if *kind == 0 {
                    patterns.push(rule.clone());
                } else if *kind == 1 {
                    mimes.push(rule.clone());
                }
            }
            out.insert(0, FileFilter { id: id.clone(), label: pf.0.clone(), patterns, mimes });
            map.insert(id.clone(), pf);
            current_id = id;
        } else if let Some(first) = out.first() {
            current_id = first.id.clone();
        }
    }

    (out, current_id, map)
}

fn parse_choices(opts: &HashMap<String, OwnedValue>) -> Vec<FileChoice> {
    let raw: Vec<PortalChoice> = opts
        .get("choices")
        .and_then(|v| Vec::<PortalChoice>::try_from(v.clone()).ok())
        .unwrap_or_default();
    raw.into_iter()
        .map(|(id, label, options, selected)| FileChoice { id, label, options, selected })
        .collect()
}

/// Infer the best Kvarts UI preset (thumbnail grid for images/video, etc.) from portal filters.
fn infer_preset(mode: FileMode, filters: &[FileFilter], current_filter: &str) -> String {
    if mode == FileMode::Folder {
        return "folder".into();
    }
    let active = filters.iter().find(|f| f.id == current_filter).or_else(|| filters.first());
    let Some(f) = active else { return "file".into() };
    if f.patterns.iter().any(|p| p == "*" || p == "*.*") || f.mimes.iter().any(|m| m == "*" || m == "*/*") {
        return "file".into();
    }
    let mut has_img = false;
    let mut has_vid = false;
    let mut has_aud = false;
    let mut has_other = false;

    for m in &f.mimes {
        let m = m.to_ascii_lowercase();
        if m.starts_with("image/") {
            has_img = true;
        } else if m.starts_with("video/") {
            has_vid = true;
        } else if m.starts_with("audio/") {
            has_aud = true;
        } else {
            has_other = true;
        }
    }
    for p in &f.patterns {
        let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match crate::fs::classify(&ext, false).0 {
            "image" => has_img = true,
            "video" => has_vid = true,
            "audio" => has_aud = true,
            _ => has_other = true,
        }
    }
    if has_other {
        return "file".into();
    }
    match (has_img, has_vid, has_aud) {
        (true, false, false) => "image".into(),
        (false, true, false) => "video".into(),
        (false, false, true) => "audio".into(),
        (true, true, _) | (true, _, true) | (_, true, true) => "media".into(),
        _ => "file".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_image_preset_from_portal_filters() {
        let img = FileFilter { id: "pf_0".into(), label: "Images".into(), patterns: vec!["*.png".into(), "*.jpg".into()], mimes: vec!["image/*".into()] };
        assert_eq!(infer_preset(FileMode::Open, &[img], "pf_0"), "image");

        let vid = FileFilter { id: "pf_0".into(), label: "Videos".into(), patterns: vec!["*.mp4".into()], mimes: vec![] };
        assert_eq!(infer_preset(FileMode::Open, &[vid], "pf_0"), "video");

        let all = FileFilter { id: "pf_0".into(), label: "All".into(), patterns: vec!["*".into()], mimes: vec![] };
        assert_eq!(infer_preset(FileMode::Open, &[all], "pf_0"), "file");
    }

    #[test]
    fn nul_terminated_byte_paths_decode_cleanly() {
        assert_eq!(bytes_to_path(b"/home/u/Pictures\0".to_vec()), "/home/u/Pictures");
        assert_eq!(bytes_to_path(b"/tmp/test".to_vec()), "/tmp/test");
    }
}
