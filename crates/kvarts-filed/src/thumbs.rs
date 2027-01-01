//! FreeDesktop-compatible thumbnail cache (`~/.cache/thumbnails/{normal,large}`).
//!
//! Uses standard MD5 of the `file://` percent-encoded canonical URI so thumbnails are shared
//! seamlessly with Dolphin, Thunar, Nautilus, and other Linux apps.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

/// Guard against decompression bombs (both file size and pixel count)
const MAX_IMAGE_BYTES: u64 = 80 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 120_000_000;
const VIDEO_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbSize {
    Normal,
    Large,
    XLarge,
}

impl ThumbSize {
    pub fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("large") { Self::Large } else { Self::Normal }
    }

    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Large => "large",
            Self::XLarge => "x-large",
        }
    }

    pub fn px(self) -> u32 {
        match self {
            Self::Normal => 128,
            Self::Large => 256,
            Self::XLarge => 512,
        }
    }
}

pub use kvarts_proto::uri::of as file_uri;

/// Pure-Rust RFC 1321 MD5 returning 32 lowercase hex characters.
pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0): (u32, u32, u32, u32) = (0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476);
    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

pub fn cache_root() -> PathBuf {
    if let Some(c) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(c).join("thumbnails")
    } else {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache/thumbnails")
    }
}

pub fn thumb_path_for(path: &Path, size: ThumbSize) -> PathBuf {
    let uri = file_uri(path);
    let hash = md5_hex(uri.as_bytes());
    cache_root().join(size.dir_name()).join(format!("{hash}.png"))
}

fn mtime_secs(m: &std::fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Returns an existing, up-to-date cached thumbnail path (O(1) stat only, no decoding).
pub fn cached_thumb(path: &Path, src_mtime: i64, size: ThumbSize) -> Option<String> {
    let dst = thumb_path_for(path, size);
    let meta = std::fs::metadata(&dst).ok()?;
    if meta.is_file() && meta.len() > 0 && mtime_secs(&meta) >= src_mtime {
        dst.into_os_string().into_string().ok()
    } else {
        None
    }
}

/// Also check `large` if `normal` is absent (or vice versa) so already-cached thumbnails appear at once.
pub fn any_cached_thumb(path: &Path, src_mtime: i64) -> String {
    cached_thumb(path, src_mtime, ThumbSize::Large)
        .or_else(|| cached_thumb(path, src_mtime, ThumbSize::Normal))
        .unwrap_or_default()
}

/// Generate (or reuse cached) thumbnail for an image or video file. Blocking; call from `spawn_blocking`.
pub fn generate(path: &Path, size: ThumbSize, allow_video: bool) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let src_mtime = mtime_secs(&meta);
    if let Some(hit) = cached_thumb(path, src_mtime, size) {
        return Some(hit);
    }

    // Never thumbnail files already inside the thumbnail cache
    let root = cache_root();
    if path.starts_with(&root) {
        return path.to_str().map(str::to_string);
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let dst = thumb_path_for(path, size);
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // a file no picture can be made of is not tried again at every scroll
    static FAILED: Mutex<Option<HashMap<(PathBuf, bool), i64>>> = Mutex::new(None);
    let key = (path.to_path_buf(), allow_video);
    if FAILED.lock().unwrap().as_ref().is_some_and(|f| f.get(&key) == Some(&src_mtime)) {
        return None;
    }
    // the same picture may be asked for twice at once
    static TURN: AtomicU64 = AtomicU64::new(0);
    let tmp = dst.with_extension(format!("png.tmp.{}.{}", std::process::id(), TURN.fetch_add(1, Ordering::Relaxed)));

    let ok = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => {
            if meta.len() > MAX_IMAGE_BYTES {
                false
            } else {
                make_image_thumb(path, &tmp, size.px())
            }
        }
        // SVG / AVIF / JXL: Qt handles SVG directly; for AVIF/JXL try ffmpeg as a soft fallback
        "svg" => return path.to_str().map(str::to_string),
        "avif" | "jxl" => make_ffmpeg_image_thumb(path, &tmp, size.px()),
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "wmv" | "ogv" | "mts" | "m2ts" if allow_video => {
            make_video_thumb(path, &tmp, size.px())
        }
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wma" => {
            make_audio_cover_thumb(path, &tmp, size.px())
        }
        _ => false,
    };

    if ok && std::fs::rename(&tmp, &dst).is_ok() {
        dst.into_os_string().into_string().ok()
    } else {
        let _ = std::fs::remove_file(&tmp);
        let mut failed = FAILED.lock().unwrap();
        let failed = failed.get_or_insert_default();
        if failed.len() > 10_000 {
            failed.clear();
        }
        failed.insert(key, src_mtime);
        None
    }
}

/// Width and height as the picture is seen; reads only the beginning of the file
pub fn upright_size(src: &Path) -> Option<(u32, u32)> {
    // Only EXIF-capable formats need a decoder for orientation; header-only probe is ~10-50x faster for PNG/GIF/BMP/SVG.
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
    let may_rotate = matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "tif" | "tiff" | "webp" | "heif" | "heic" | "avif");
    if !may_rotate {
        return imagesize::size(src).ok().map(|d| (d.width as u32, d.height as u32));
    }
    use image::ImageDecoder;
    use image::metadata::Orientation as O;
    let turned = |src: &Path| -> image::ImageResult<(u32, u32)> {
        let mut decoder = image::ImageReader::open(src)?.with_guessed_format()?.into_decoder()?;
        let (w, h) = decoder.dimensions();
        Ok(match decoder.orientation()? {
            O::Rotate90 | O::Rotate270 | O::Rotate90FlipH | O::Rotate270FlipH => (h, w),
            _ => (w, h),
        })
    };
    turned(src).ok().or_else(|| imagesize::size(src).ok().map(|d| (d.width as u32, d.height as u32)))
}

/// The picture as it is meant to be seen: a photo from a phone lies on its side in the file
fn open_upright(src: &Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(src)?.with_guessed_format()?.into_decoder()?;
    let turn = decoder.orientation()?;
    let mut img = image::DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(turn);
    Ok(img)
}

fn make_image_thumb(src: &Path, tmp: &Path, px: u32) -> bool {
    if let Ok(dim) = imagesize::size(src)
        && (dim.width as u64).saturating_mul(dim.height as u64) > MAX_IMAGE_PIXELS {
            return false;
        }
    let Ok(img) = open_upright(src) else { return false };
    let thumb = img.thumbnail(px, px);
    thumb.save_with_format(tmp, image::ImageFormat::Png).is_ok()
}

fn make_ffmpeg_image_thumb(src: &Path, tmp: &Path, px: u32) -> bool {
    let filter = format!("scale='min({px},iw)':'min({px},ih)':force_original_aspect_ratio=decrease");
    run_with_timeout(
        Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-i"])
            .arg(src)
            .args(["-frames:v", "1", "-vf", &filter, "-f", "image2", "-vcodec", "png"])
            .arg(tmp),
        VIDEO_TIMEOUT,
    )
}

fn make_video_thumb(src: &Path, tmp: &Path, px: u32) -> bool {
    // Prefer ffmpegthumbnailer (fast, skips blank intro frames automatically)
    if run_with_timeout(
        Command::new("ffmpegthumbnailer")
            .arg("-i")
            .arg(src)
            .arg("-o")
            .arg(tmp)
            .args(["-s", &px.to_string(), "-c", "png", "-q", "8"]),
        VIDEO_TIMEOUT,
    ) {
        return true;
    }
    // Fallback to ffmpeg
    let filter = format!("scale='min({px},iw)':'min({px},ih)':force_original_aspect_ratio=decrease");
    run_with_timeout(
        Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-ss", "00:00:01", "-i"])
            .arg(src)
            .args(["-frames:v", "1", "-vf", &filter, "-f", "image2", "-vcodec", "png"])
            .arg(tmp),
        VIDEO_TIMEOUT,
    )
}

fn make_audio_cover_thumb(src: &Path, tmp: &Path, px: u32) -> bool {
    let filter = format!("scale='min({px},iw)':'min({px},ih)':force_original_aspect_ratio=decrease");
    run_with_timeout(
        Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-i"])
            .arg(src)
            .args(["-an", "-map", "0:v:0", "-frames:v", "1", "-vf", &filter, "-f", "image2", "-vcodec", "png"])
            .arg(tmp),
        VIDEO_TIMEOUT,
    )
}

fn run_with_timeout(cmd: &mut Command, timeout: Duration) -> bool {
    let Ok(mut child) = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return st.success(),
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5_hex(b"file:///home/user/my%20pic.png"), "625b86d9682e4cc18d812bdacf3df8b1");
    }

    #[test]
    fn uri_percent_encodes_spaces_and_specials() {
        assert_eq!(file_uri(Path::new("/home/u/a b#1%2.png")), "file:///home/u/a%20b%231%252.png");
    }
}
