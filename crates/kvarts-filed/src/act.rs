//! What is done with files outside the file manager: by a notification about them or by the shelf.
use crate::{Core, ops, trash};
use kvarts_proto::FileAct;
use std::{path::{Path, PathBuf}, sync::Arc};

pub fn run(core: &Arc<Core>, what: FileAct, paths: Vec<String>) {
    let Some(first) = paths.first().cloned() else { return };
    match what {
        FileAct::Reveal => {
            let (paths, select) = shown(&paths);
            core.open_manager(paths, select);
        }
        FileAct::Edit => capture("EditFile", first),
        FileAct::Save => capture("SaveShot", first),
        FileAct::Shelf => core.shelf_add(paths, String::new(), true, None),
        FileAct::Archive => {
            let beside = Path::new(&first).parent().unwrap_or(Path::new("/"));
            archive(core, paths, beside);
        }
        _ => {
            let core = core.clone();
            tokio::task::spawn_blocking(move || {
                let done = match what {
                    FileAct::Open => paths.iter().try_for_each(|p| ops::open_file(p)),
                    FileAct::Copy => {
                        copy(&paths);
                        Ok(())
                    }
                    _ => {
                        let (moved, error) = trash::trash(&paths);
                        if !moved.is_empty() {
                            core.undo.lock().unwrap().push(ops::UndoAction::trash(moved));
                            core.notify_undo_state();
                        }
                        error.map_or(Ok(()), Err)
                    }
                };
                if let Err(e) = done {
                    eprintln!("kvarts-filed: {what:?}: {e}");
                }
            });
        }
    }
}

/// What the file manager is to open: the files that are still there, selected, or the nearest folder that is.
fn shown(paths: &[String]) -> (Vec<String>, bool) {
    let there: Vec<String> = paths.iter().filter(|p| Path::new(p).symlink_metadata().is_ok()).cloned().collect();
    if !there.is_empty() {
        return (there, true);
    }
    let folder = paths.first().and_then(|p| Path::new(p).ancestors().skip(1).find(|a| a.is_dir()));
    (folder.map(|f| f.display().to_string()).into_iter().collect(), false)
}

/// One PNG goes as a picture, so that it can be pasted into a chat; anything else goes as files.
fn copy(paths: &[String]) {
    if let [one] = paths
        && ops::mime_of(Path::new(one), false) == "image/png"
        && let Ok(file) = std::fs::File::open(one)
    {
        if let Ok(mut child) = std::process::Command::new("wl-copy").args(["--type", "image/png"]).stdin(file).spawn() {
            let _ = child.wait();
        }
        return;
    }
    ops::sync_wayland_clipboard("copy", paths);
}

pub fn copy_text(text: &str) {
    use std::io::Write;
    let started = std::process::Command::new("wl-copy").args(["--type", "text/plain;charset=utf-8"]).stdin(std::process::Stdio::piped()).spawn();
    if let Ok(mut child) = started {
        if let Some(mut to) = child.stdin.take() {
            let _ = to.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

/// Pack the files into an archive in `beside` and show it there
pub fn archive(core: &Arc<Core>, paths: Vec<String>, beside: &Path) {
    if paths.is_empty() {
        return;
    }
    let to = archive_of(&paths, beside);
    let core = core.clone();
    let paths: Vec<_> = paths.into_iter().map(Into::into).collect();
    tokio::task::spawn_blocking(move || match ops::pack(&paths, &to, "zip", &mut |_, _| false) {
        Ok(made) => core.open_manager(vec![made.display().to_string()], true),
        Err(e) => eprintln!("kvarts-filed: archive: {}", e.text()),
    });
}

fn archive_of(paths: &[String], beside: &Path) -> PathBuf {
    let name = Path::new(&paths[0]).file_stem().unwrap_or_default().to_string_lossy();
    beside.join(format!("{name}.zip"))
}

/// Ask the screenshot service (kvarts-wmd)
fn capture(method: &'static str, path: String) {
    tokio::spawn(async move {
        let Ok(bus) = zbus::Connection::session().await else { return };
        let to = "org.freedesktop.impl.portal.desktop.kvarts.screen";
        if let Err(e) = bus.call_method(Some(to), "/org/kvarts/Capture", Some("org.kvarts.Capture"), method, &path).await {
            eprintln!("kvarts-filed: {method}: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_gone_leads_to_its_folder() {
        let dir = std::env::temp_dir().join(format!("kvarts-act-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("no/b"));
        std::fs::write(&a, "").unwrap();
        let s = |p: &Path| p.display().to_string();
        assert_eq!(shown(&[s(&a), s(&b)]), (vec![s(&a)], true));
        assert_eq!(shown(&[s(&b)]), (vec![s(&dir)], false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn archive_is_named_after_the_first_file() {
        assert_eq!(archive_of(&["/x/a.png".into(), "/y/b".into()], Path::new("/z")), Path::new("/z/a.zip"));
    }
}
