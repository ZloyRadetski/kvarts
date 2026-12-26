//! Lazy metadata inspection for the file picker's preview panel:
//! images (dimensions), video/audio (ffprobe duration, codec, tags, cover art),
//! directories (item count), text files (first lines), and archives / Kvarts packages (`kvarts.toml`).
use kvarts_proto::{FileMeta, KvartsPkgMeta};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, UNIX_EPOCH},
};

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const TEXT_PEEK_BYTES: usize = 8192;
const MAX_LINES: usize = 20;

pub fn inspect(path_str: &str) -> FileMeta {
    let path = Path::new(path_str);
    let Ok(meta) = std::fs::metadata(path) else {
        return FileMeta { path: path_str.into(), ..Default::default() };
    };
    let is_dir = meta.is_dir();
    let ext = if is_dir {
        String::new()
    } else {
        path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
    };
    let (kind, mime, _) = crate::fs::classify(&ext, is_dir);
    let size = if is_dir { 0 } else { meta.len() };
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut out = FileMeta {
        path: path_str.into(),
        kind: kind.into(),
        is_dir,
        size,
        mtime,
        mime: mime.into(),
        ..Default::default()
    };

    if is_dir {
        if let Ok(rd) = std::fs::read_dir(path) {
            out.item_count = rd.take(10_000).count() as u32;
        }
        // Check if directory itself is an unpacked Kvarts package
        let manifest = path.join("kvarts.toml");
        if manifest.is_file()
            && let Ok(text) = std::fs::read_to_string(&manifest) {
                out.kvarts_pkg = parse_kvarts_toml(&text);
            }
        return out;
    }

    match kind {
        "image" => {
            if let Ok(dim) = imagesize::size(path) {
                out.width = dim.width as u32;
                out.height = dim.height as u32;
            }
            if ext == "svg" {
                out.thumb = path_str.into();
            } else {
                out.thumb = crate::thumbs::any_cached_thumb(path, mtime);
            }
        }
        "video" | "audio" => {
            let has_cover = probe_media(path, &mut out);
            if kind == "video" {
                out.thumb = crate::thumbs::any_cached_thumb(path, mtime);
            } else if has_cover {
                out.thumb = crate::thumbs::generate(path, crate::thumbs::ThumbSize::Large, false).unwrap_or_default();
            }
        }
        "archive" => {
            inspect_archive(path, &ext, &mut out);
        }
        "text" => {
            if path.file_name().and_then(|n| n.to_str()) == Some("kvarts.toml")
                && let Ok(text) = std::fs::read_to_string(path) {
                    out.kvarts_pkg = parse_kvarts_toml(&text);
                }
            out.lines = peek_text_lines(path);
        }
        _ => {}
    }

    out
}

pub fn peek_text_lines(path: &Path) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let mut buf = vec![0u8; TEXT_PEEK_BYTES];
    let Ok(n) = f.read(&mut buf) else { return vec![] };
    buf.truncate(n);
    if buf.contains(&0) {
        return vec![];
    }
    let text = String::from_utf8_lossy(&buf);
    text.lines().take(MAX_LINES).map(|l| l.chars().take(120).collect()).collect()
}

pub fn probe_media(path: &Path, out: &mut FileMeta) -> bool {
    let Some(bytes) = run_capture(
        Command::new("ffprobe")
            .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
            .arg(path),
        PROBE_TIMEOUT,
    ) else {
        return false;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return false };
    let mut has_cover = false;

    if let Some(fmt) = v.get("format") {
        if let Some(dur) = fmt.get("duration").and_then(|d| d.as_str()).and_then(|s| s.parse::<f64>().ok())
            && dur.is_finite() && dur > 0.0 {
                out.duration_ms = (dur * 1000.0) as u64;
            }
        if let Some(br) = fmt.get("bit_rate").and_then(|b| b.as_str()).and_then(|s| s.parse::<u64>().ok()) {
            out.bitrate_kbps = (br / 1000) as u32;
        }
        if let Some(tags) = fmt.get("tags").and_then(|t| t.as_object()) {
            let tag = |k: &str| {
                tags.iter()
                    .find(|(tk, _)| tk.eq_ignore_ascii_case(k))
                    .and_then(|(_, tv)| tv.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            out.title = tag("title");
            out.artist = tag("artist");
            out.album = tag("album");
        }
    }

    if let Some(streams) = v.get("streams").and_then(|s| s.as_array()) {
        for s in streams {
            let ctype = s.get("codec_type").and_then(|x| x.as_str()).unwrap_or("");
            let cname = s.get("codec_name").and_then(|x| x.as_str()).unwrap_or("");
            if ctype == "video" {
                let is_cover = s.get("disposition").and_then(|d| d.get("attached_pic")).and_then(|x| x.as_i64()) == Some(1);
                if is_cover {
                    has_cover = true;
                } else if out.width == 0 {
                    out.width = s.get("width").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                    out.height = s.get("height").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                    if out.codec.is_empty() && !cname.is_empty() {
                        out.codec = cname.to_uppercase();
                    }
                }
            } else if ctype == "audio" && out.codec.is_empty() && !cname.is_empty() {
                out.codec = cname.to_uppercase();
            }
        }
    }
    has_cover
}

fn inspect_archive(path: &Path, ext: &str, out: &mut FileMeta) {
    let lower = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    let is_tar_gz = lower.ends_with(".tar.gz") || ext == "tgz";
    let is_tar = ext == "tar";

    if (is_tar || is_tar_gz)
        && inspect_tar_native(path, is_tar_gz, out) {
            return;
        }

    // Use bsdtar (handles zip, 7z, tar.xz, tar.zst, tar.bz2, rar) with unzip fallback for zip
    let list_bytes = run_capture(Command::new("bsdtar").arg("-tf").arg(path), PROBE_TIMEOUT).or_else(|| {
        if ext == "zip" {
            run_capture(Command::new("unzip").args(["-Z1"]).arg(path), PROBE_TIMEOUT)
        } else {
            None
        }
    });
    let Some(bytes) = list_bytes else { return };
    let text = String::from_utf8_lossy(&bytes);
    let mut entries: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    out.item_count = entries.len() as u32;

    // Look for kvarts.toml at root or 1 directory deep
    let manifest_entry = entries.iter().copied().find(|e| {
        let clean = e.trim_start_matches("./");
        clean == "kvarts.toml" || (clean.ends_with("/kvarts.toml") && clean.matches('/').count() == 1)
    });

    entries.truncate(MAX_LINES);
    out.lines = entries.into_iter().map(|s| s.chars().take(100).collect()).collect();

    if let Some(entry) = manifest_entry {
        let raw = run_capture(Command::new("bsdtar").args(["-xOf"]).arg(path).arg(entry), PROBE_TIMEOUT).or_else(|| {
            if ext == "zip" {
                run_capture(Command::new("unzip").arg("-p").arg(path).arg(entry), PROBE_TIMEOUT)
            } else {
                None
            }
        });
        if let Some(b) = raw.filter(|b| b.len() <= 64 * 1024)
            && let Ok(s) = std::str::from_utf8(&b) {
                out.kvarts_pkg = parse_kvarts_toml(s);
            }
    }
}

fn inspect_tar_native(path: &Path, gz: bool, out: &mut FileMeta) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let reader: Box<dyn Read> = if gz { Box::new(flate2::read::GzDecoder::new(f)) } else { Box::new(f) };
    let mut ar = tar::Archive::new(reader);
    let Ok(entries) = ar.entries() else { return false };
    let mut count = 0u32;
    for entry in entries.flatten() {
        let Ok(p) = entry.path() else { continue };
        let name = p.to_string_lossy().into_owned();
        count = count.saturating_add(1);
        if out.lines.len() < MAX_LINES {
            out.lines.push(name.chars().take(100).collect());
        }
        let clean = name.trim_start_matches("./");
        if out.kvarts_pkg.is_none() && (clean == "kvarts.toml" || (clean.ends_with("/kvarts.toml") && clean.matches('/').count() == 1)) {
            let mut s = String::new();
            if entry.take(64 * 1024).read_to_string(&mut s).is_ok() {
                out.kvarts_pkg = parse_kvarts_toml(&s);
            }
        }
    }
    out.item_count = count;
    true
}

fn parse_kvarts_toml(text: &str) -> Option<KvartsPkgMeta> {
    let val: toml::Value = toml::from_str(text).ok()?;
    let tbl = val.as_table()?;
    let str_of = |k: &str| tbl.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let id = str_of("id");
    let slot = str_of("slot");
    if id.is_empty() && slot.is_empty() {
        return None;
    }
    let permissions = tbl
        .get("permissions")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    Some(KvartsPkgMeta {
        id,
        name: str_of("name"),
        slot,
        version: str_of("version"),
        description: str_of("description"),
        author: str_of("author"),
        permissions,
    })
}

fn run_capture(cmd: &mut Command, timeout: Duration) -> Option<Vec<u8>> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(256 * 1024).read_to_end(&mut buf);
        buf
    });
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let buf = reader.join().ok()?;
                return if st.success() { Some(buf) } else { None };
            }
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = reader.join();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kvarts_package_manifest_in_tar() {
        let dir = std::env::temp_dir().join(format!("kvarts-filed-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tar_path = dir.join("demo.tar");
        {
            let f = std::fs::File::create(&tar_path).unwrap();
            let mut b = tar::Builder::new(f);
            let toml = b"id = \"demo\"\nname = \"Demo\"\nslot = \"widget\"\nversion = \"1.2.0\"\npermissions = [\"audio\"]\n";
            let mut hdr = tar::Header::new_gnu();
            hdr.set_size(toml.len() as u64);
            hdr.set_cksum();
            b.append_data(&mut hdr, "demo/kvarts.toml", &toml[..]).unwrap();
            b.finish().unwrap();
        }
        let m = inspect(&tar_path.display().to_string());
        assert_eq!(m.kind, "archive");
        assert_eq!(m.item_count, 1);
        let pkg = m.kvarts_pkg.expect("kvarts.toml detected");
        assert_eq!(pkg.id, "demo");
        assert_eq!(pkg.slot, "widget");
        assert_eq!(pkg.permissions, vec!["audio"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
