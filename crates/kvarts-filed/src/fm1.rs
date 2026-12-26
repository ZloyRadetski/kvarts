//! D-Bus `org.freedesktop.FileManager1` backend for `kvarts-filed`.
//!
//! Lets browsers, chat apps, and desktop tools invoke "Show in folder" and open Kvarts Files
//! directly at the target folder with the item selected.
use crate::{fs, Core};
use std::sync::Arc;
use zbus::interface;

pub const BUS_NAME: &str = "org.freedesktop.FileManager1";
pub const OBJECT_PATH: &str = "/org/freedesktop/FileManager1";

pub struct FileManager1 {
    core: Arc<Core>,
}

fn uri_to_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let after_host = if rest.starts_with('/') {
            rest
        } else {
            rest.find('/').map(|i| &rest[i..]).unwrap_or(rest)
        };
        fs::percent_decode(after_host)
    } else {
        trimmed.to_string()
    }
}

#[interface(name = "org.freedesktop.FileManager1")]
impl FileManager1 {
    async fn show_folders(&self, uris: Vec<String>, _startup_id: &str) -> zbus::fdo::Result<()> {
        let paths: Vec<String> = uris.iter().map(|u| uri_to_path(u)).filter(|p| !p.is_empty()).collect();
        self.core.open_manager(paths, false);
        Ok(())
    }

    async fn show_items(&self, uris: Vec<String>, _startup_id: &str) -> zbus::fdo::Result<()> {
        let paths: Vec<String> = uris.iter().map(|u| uri_to_path(u)).filter(|p| !p.is_empty()).collect();
        self.core.open_manager(paths, true);
        Ok(())
    }

    async fn show_item_properties(&self, uris: Vec<String>, _startup_id: &str) -> zbus::fdo::Result<()> {
        let paths: Vec<String> = uris.iter().map(|u| uri_to_path(u)).filter(|p| !p.is_empty()).collect();
        self.core.open_manager(paths, true);
        Ok(())
    }
}

pub async fn serve(core: Arc<Core>) -> anyhow::Result<zbus::Connection> {
    let conn = zbus::Connection::session().await?;
    conn.object_server().at(OBJECT_PATH, FileManager1 { core }).await?;
    conn.request_name(BUS_NAME).await?;
    Ok(conn)
}
