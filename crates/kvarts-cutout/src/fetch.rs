//! Downloads: ONNX Runtime (once, for all models) and the models. `curl` does the transfer; a file takes its
//! name only after its checksum matched.

use crate::{Model, models_dir};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const RUNTIME: &str = "onnxruntime-linux-x64-1.24.4";
const RUNTIME_URL: &str = "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-linux-x64-1.24.4.tgz";
const RUNTIME_SHA256: &str = "3a211fbea252c1e66290658f1b735b772056149f28321e71c308942cdb54b747";
const RUNTIME_BYTES: u64 = 8_155_822;

pub fn runtime() -> PathBuf {
    models_dir().join(RUNTIME).join("lib/libonnxruntime.so.1.24.4")
}

/// The line `cancel` on the input stops the download. (Killing this program would leave curl running.)
static CANCELED: AtomicBool = AtomicBool::new(false);

fn listen() {
    std::thread::spawn(|| {
        if std::io::stdin().lines().map_while(Result::ok).any(|l| l == "cancel") {
            CANCELED.store(true, Ordering::Relaxed);
        }
    });
}

/// Waits for `child`, calling `tick` meanwhile; `None` when it was stopped by `stop`.
fn wait(child: &mut Child, stop: &AtomicBool, mut tick: impl FnMut()) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if stop.load(Ordering::Relaxed) {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        tick();
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn fetch(model: &Model) -> Result<()> {
    if !cfg!(target_arch = "x86_64") {
        bail!("arch");
    }
    listen();
    let dir = models_dir();
    std::fs::create_dir_all(&dir).context("disk")?;
    // a second monitor or a second click waits for the first download instead of writing over it
    let lock = std::fs::File::create(dir.join(".lock")).context("disk")?;
    lock.lock().context("disk")?;

    let need_runtime = !runtime().is_file();
    let need_model = !dir.join(model.file).is_file();
    let total = if need_runtime { RUNTIME_BYTES } else { 0 } + if need_model { model.bytes } else { 0 };
    let mut done = 0;
    if need_runtime {
        let tgz = dir.join("runtime.tgz");
        download(RUNTIME_URL, RUNTIME_SHA256, &tgz, done, total)?;
        // unpacked aside and moved into place only when the library is in it: no half-runtime is ever found
        let stage = dir.join(format!(".unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&stage);
        std::fs::create_dir_all(&stage).context("disk")?;
        let ok = Command::new("tar")
            .args(["--no-same-owner", "--no-same-permissions", "-xzf"])
            .arg(&tgz)
            .arg("-C")
            .arg(&stage)
            .status()
            .context("disk")?
            .success();
        let _ = std::fs::remove_file(&tgz);
        let placed = ok && stage.join(RUNTIME).join("lib/libonnxruntime.so.1.24.4").is_file() && {
            let target = dir.join(RUNTIME);
            let _ = std::fs::remove_dir_all(&target);
            std::fs::rename(stage.join(RUNTIME), &target).is_ok()
        };
        let _ = std::fs::remove_dir_all(&stage);
        if !placed || !runtime().is_file() {
            bail!("disk");
        }
        done += RUNTIME_BYTES;
    }
    if need_model {
        download(model.url, model.sha256, &dir.join(model.file), done, total)?;
    }
    Ok(())
}

fn download(url: &str, sha256: &str, to: &Path, before: u64, total: u64) -> Result<()> {
    if sha256.len() != 64 {
        bail!("checksum");
    }
    let part = to.with_extension("part");
    let mut curl = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20"])
        // a transfer that stalls is given up on, however long the whole may take
        .args(["--speed-limit", "1000", "--speed-time", "60", "--output"])
        .arg(&part)
        .arg(url)
        .spawn()
        .context("network")?;
    let status = wait(&mut curl, &CANCELED, || {
        let have = std::fs::metadata(&part).map_or(0, |m| m.len());
        println!("{}", serde_json::json!({ "progress": ((before + have) as f64 / total.max(1) as f64).min(0.99) }));
    })
    .context("network")?;
    let Some(status) = status else {
        let _ = std::fs::remove_file(&part);
        bail!("canceled");
    };
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        bail!("network");
    }
    let sum = Command::new("sha256sum").arg(&part).output().context("disk")?;
    let text = String::from_utf8_lossy(&sum.stdout);
    let got: String = text.chars().take(64).collect();
    if !sum.status.success() || got != sha256 {
        let _ = std::fs::remove_file(&part);
        bail!("checksum");
    }
    std::fs::rename(&part, to).context("disk")
}

#[cfg(test)]
mod tests {
    #[test]
    fn checksums_are_64_hex() {
        for s in [super::RUNTIME_SHA256] {
            assert!(s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn the_runtime_is_pinned_to_one_release() {
        assert!(super::RUNTIME_URL.starts_with("https://"));
        assert!(super::RUNTIME_URL.ends_with(&format!("{}.tgz", super::RUNTIME)));
        assert!(super::RUNTIME_URL.contains("1.24.4") && super::RUNTIME.contains("1.24.4"));
        assert!(super::RUNTIME_BYTES > 1_000_000);
    }

    #[test]
    fn model_downloads_are_https_with_checksums() {
        for m in crate::MODELS.iter().chain(&crate::DEPTH_MODELS) {
            assert!(m.url.starts_with("https://"), "{}", m.id);
            assert!(m.sha256.len() == 64 && m.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "{}", m.id);
            assert!(m.file.ends_with(".onnx"));
            assert!(m.bytes > 1_000_000);
        }
    }

    #[test]
    fn a_canceled_download_is_stopped() {
        use super::*;
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let stop = AtomicBool::new(false);
        let status = wait(&mut child, &stop, || stop.store(true, Ordering::Relaxed)).unwrap();
        assert!(status.is_none());
        assert!(child.try_wait().unwrap().is_some());
    }
}
