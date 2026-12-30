//! Downloads: ONNX Runtime (once, for all models) and the models. A file takes its name only after its
//! checksum matched (`kvarts_config::net`).

use crate::{Model, models_dir};
use anyhow::{Context, Result, bail};
use kvarts_config::net;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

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
    // the sizes known here are for the progress; the checksum decides
    net::download(url, sha256, 4 * total.max(1), to, || CANCELED.load(Ordering::Relaxed), |have| {
        println!("{}", serde_json::json!({ "progress": ((before + have) as f64 / total.max(1) as f64).min(0.99) }));
    })
    .map_err(|e| anyhow::anyhow!(e.code()))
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
}
