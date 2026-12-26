//! Pictures of notifications. The ones programs send (as pixels, or as a file they remove a moment later) are kept
//! small in ~/.local/state/kvarts/notifications/, readable by the user only, as long as a notification needs them.
use image::{ImageReader, Limits, RgbaImage};
use kvarts_proto::{FileCommand, FileEvent, uri};
use std::{
    collections::HashMap,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use zbus::zvariant::{Array, OwnedValue, Structure};

/// the longest side of a kept picture
const SIDE: u32 = 512;
const MAX_SIDE: u32 = 16384;
const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 50;

pub fn folder() -> PathBuf {
    crate::history::path().with_extension("")
}

/// The picture passed as pixels: `image-data` (iiibiiay) and its two older names
pub fn from_hints(h: &HashMap<String, OwnedValue>) -> Option<RgbaImage> {
    let s = ["image-data", "image_data", "icon_data"].iter().find_map(|k| h.get(*k))?.downcast_ref::<Structure>().ok()?;
    let f = s.fields();
    let int = |i: usize| f.get(i)?.downcast_ref::<i32>().ok();
    let bytes: Vec<u8> = f.get(6)?.downcast_ref::<Array>().ok()?.try_into().ok()?;
    pixels(int(0)?, int(1)?, int(2)?, int(4)?, int(5)?, &bytes)
}

fn pixels(w: i32, h: i32, stride: i32, bits: i32, channels: i32, data: &[u8]) -> Option<RgbaImage> {
    let (w, h, stride, n) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?, usize::try_from(stride).ok()?, usize::try_from(channels).ok()?);
    let row = w as usize * n;
    if bits != 8 || !(3..=4).contains(&n) || w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || stride < row {
        return None;
    }
    // the last row may come without its padding
    if data.len() < stride.checked_mul(h as usize - 1)?.checked_add(row)? {
        return None;
    }
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for line in data.chunks(stride).take(h as usize) {
        for p in line[..row].chunks_exact(n) {
            out.extend_from_slice(&[p[0], p[1], p[2], if n == 4 { p[3] } else { 255 }]);
        }
    }
    RgbaImage::from_raw(w, h, out)
}

/// A picture file, whatever its name says; None when it is no picture or too large a one
pub fn from_file(path: &Path) -> Option<RgbaImage> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let mut r = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    r.limits(limits);
    Some(r.decode().ok()?.into_rgba8())
}

/// Shrink and keep under `path`; the size it was given in
pub fn keep(img: RgbaImage, path: &Path) -> Option<(u32, u32)> {
    let size = img.dimensions();
    let small = if size.0.max(size.1) > SIDE { image::DynamicImage::from(img).thumbnail(SIDE, SIDE).into_rgba8() } else { img };
    let mut png = std::io::Cursor::new(vec![]);
    small.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let write = || -> std::io::Result<()> {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path.parent().unwrap_or(Path::new("/")))?;
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(png.get_ref())
    };
    write().inspect_err(|e| eprintln!("picture not kept: {e}")).ok()?;
    Some(size)
}

/// Remove the kept pictures nothing in `used` names
pub fn prune(dir: &Path, used: &dyn Fn(&str) -> bool) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "png") && !p.to_str().is_some_and(used) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The local files a notification is about: `x-kde-urls`
pub fn files(h: &HashMap<String, OwnedValue>) -> Vec<String> {
    let Some(list) = h.get("x-kde-urls").and_then(|v| v.downcast_ref::<Array>().ok()) else { return vec![] };
    list.iter()
        .filter_map(|v| v.downcast_ref::<&str>().ok())
        .take(MAX_FILES)
        .filter_map(uri::local)
        .filter(|p| p.exists())
        .filter_map(|p| p.into_os_string().into_string().ok())
        .collect()
}

/// A frame of a video, the first page of a document: whatever kvarts-filed can make a thumbnail of. Blocking.
pub fn of_other_file(path: &str) -> Option<String> {
    let cmd = FileCommand::Preview { seq: 1, path: path.into() };
    kvarts_ipc::blocking::call("files", &cmd, Duration::from_secs(8), |e| match e {
        FileEvent::ThumbReady { path: p, thumb, .. } if p == path => Some(thumb),
        _ => None,
    })
    .filter(|t| !t.is_empty())
}

pub fn size_of(path: &str) -> Option<(u32, u32)> {
    ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_with_padding_and_without_alpha() {
        // 2×2, three channels, two bytes of padding, the last row without it
        let d = [1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12];
        let img = pixels(2, 2, 8, 8, 3, &d).unwrap();
        assert_eq!(img.get_pixel(1, 1).0, [10, 11, 12, 255]);
        assert_eq!(pixels(1, 1, 4, 8, 4, &[1, 2, 3, 4]).unwrap().get_pixel(0, 0).0, [1, 2, 3, 4]);
    }

    #[test]
    fn wrong_pixels_are_refused() {
        let d = [0u8; 64];
        for (w, h, s, b, n) in [(0, 1, 4, 8, 4), (-1, 1, 4, 8, 4), (4, 4, 8, 8, 4), (4, 5, 16, 8, 4), (4, 4, 16, 16, 4), (4, 4, 16, 8, 1), (i32::MAX, i32::MAX, i32::MAX, 8, 4)] {
            assert!(pixels(w, h, s, b, n, &d).is_none(), "{w}×{h}");
        }
    }

    #[test]
    fn kept_small_private_and_removed_when_unused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("kvarts-notify-pic-{}", std::process::id()));
        let (a, b) = (dir.join("a.png"), dir.join("b.png"));
        assert_eq!(keep(RgbaImage::new(1000, 500), &a), Some((1000, 500)));
        assert_eq!(keep(RgbaImage::new(10, 20), &b), Some((10, 20)));
        assert_eq!(from_file(&a).unwrap().dimensions(), (512, 256));
        assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o600);
        let name = b.display().to_string();
        prune(&dir, &|p| p == name);
        assert!(!a.exists() && b.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
