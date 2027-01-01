//! Pictures of windows for the taskbar previews.
//!
//! KWin's `ScreenShot2.CaptureWindow` writes the raw pixels of one window into a pipe; they are scaled
//! down here and saved as a PNG in the runtime directory, and the shell is told the file's path. KWin
//! answers only a program whose desktop file asks for the interface (session/kvarts-wmd.desktop).
use anyhow::{bail, Context, Result};
use kvarts_proto::Event;
use std::{
    collections::HashMap,
    io::Read,
    os::fd::{FromRawFd, OwnedFd},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::{broadcast, mpsc};
use zbus::{zvariant, Connection};

/// previews are never drawn larger than this (the setting's maximum, doubled for HiDPI)
const MAX: (u32, u32) = (640, 400);
/// a window's raw picture is never read or built larger than this
const CAP: u64 = 64 << 20;

pub fn start(conn: Connection, events: broadcast::Sender<Event>) -> mpsc::UnboundedSender<Vec<String>> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<String>>();
    let dir = kvarts_ipc::runtime_dir().join("thumbs");
    let _ = std::fs::remove_dir_all(&dir);
    kvarts_ipc::alive::essential("window previews", async move {
        // window id -> its current file; every picture gets a new name so the shell reloads it
        let mut files: HashMap<String, PathBuf> = HashMap::new();
        let mut serial = 0u64;
        let mut complained = false;
        let mut taken: HashMap<String, std::time::Instant> = HashMap::new();
        let mut gone = events.subscribe();
        loop {
            let mut ids = tokio::select! {
                m = rx.recv() => match m { Some(ids) => ids, None => break },
                // a closed window leaves no picture behind (the files are in tmpfs, that is in RAM)
                e = gone.recv() => {
                    match e {
                        Ok(Event::Remove { id }) => {
                            if let Some(p) = files.remove(&id) { let _ = std::fs::remove_file(p); }
                            taken.remove(&id);
                        }
                        // a window hidden from screen shares leaves none either: a preview on the panel would show it
                        Ok(Event::Upsert { window: w }) if !w.hidden.is_empty() => {
                            if let Some(p) = files.remove(&w.id) {
                                let _ = std::fs::remove_file(p);
                                let _ = events.send(Event::Thumb { id: w.id, path: String::new() });
                            }
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                        _ => {}
                    }
                    continue;
                }
            };
            // requests that piled up while we were busy ask for the same pictures
            while let Ok(newer) = rx.try_recv() {
                ids = newer;
            }
            if taken.len() > 256 { taken.retain(|_, t| t.elapsed() < Duration::from_secs(5)); }
            for id in ids {
                if taken.get(&id).is_some_and(|t| t.elapsed() < Duration::from_millis(500)) { continue }
                taken.insert(id.clone(), std::time::Instant::now());
                serial += 1;
                let path = dir.join(format!("{id}-{serial}.png"));
                let shot = tokio::time::timeout(Duration::from_secs(3), capture(&conn, &id));
                let saved = match shot.await.context("KWin did not answer in time").and_then(|r| r) {
                    Ok(img) => {
                        let d = dir.clone();
                        let p = path.clone();
                        tokio::task::spawn_blocking(move || save(&d, &p, &img)).await.unwrap_or_else(|e| Err(e.into()))
                    }
                    Err(e) => Err(e),
                };
                match saved {
                    Ok(()) => {
                        let _ = events.send(Event::Thumb { id: id.clone(), path: path.display().to_string() });
                        // the one before the last may still be loading in the shell
                        if let Some(old) = files.insert(id, path) {
                            let old2 = old.clone();
                            tokio::spawn(async move {
                                tokio::time::sleep(Duration::from_secs(2)).await;
                                let _ = std::fs::remove_file(old2);
                            });
                        }
                    }
                    Err(e) if !complained => {
                        complained = true;
                        eprintln!("kvarts-wmd: no window preview: {e:#}");
                    }
                    Err(_) => {}
                }
            }
            // the capture buffers (up to 64 MB) are freed, but glibc keeps the pages: hand them back
            unsafe { libc::malloc_trim(0) };
        }
    });
    tx
}

/// RGBA, premultiplied
pub(crate) struct Image {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) px: Vec<u8>,
}

async fn capture(conn: &Connection, id: &str) -> Result<Image> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        bail!("pipe: {}", std::io::Error::last_os_error());
    }
    let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    // KWin writes while we wait for the reply: drain the pipe on another thread
    let reader = tokio::task::spawn_blocking(move || {
        let mut v = Vec::new();
        std::fs::File::from(read).take(CAP + 1).read_to_end(&mut v).map(|_| v)
    });
    let mut opts: HashMap<&str, zvariant::Value> = HashMap::new();
    opts.insert("include-decoration", true.into());
    opts.insert("include-shadow", false.into());
    let reply = conn
        .call_method(
            Some("org.kde.KWin"),
            "/org/kde/KWin/ScreenShot2",
            Some("org.kde.KWin.ScreenShot2"),
            "CaptureWindow",
            &(format!("{{{id}}}"), opts, zvariant::Fd::from(&write)),
        )
        .await;
    drop(write); // otherwise the reader never sees the end
    let info: HashMap<String, zvariant::OwnedValue> = reply?.body().deserialize()?;
    let num = |k: &str| -> Result<u32> { info.get(k).and_then(|v| u32::try_from(v).ok()).with_context(|| format!("no {k} in KWin's reply")) };
    let (w, h, stride, format) = (num("width")?, num("height")?, num("stride")?, num("format")?);
    if w as u64 * h as u64 * 4 > CAP || stride as u64 * h as u64 > CAP { bail!("picture too large ({w}×{h})") }
    let raw = reader.await??;
    tokio::task::spawn_blocking(move || convert_owned(raw, w, h, stride, format)).await?
}

/// KWin sends QImage data: ARGB32 (premultiplied or not) is B,G,R,A in memory, RGBA8888 is R,G,B,A.
/// Mutates `raw` in-place to avoid allocating a second full-resolution buffer (saves 33–128 MiB peak).
pub(crate) fn convert_owned(mut raw: Vec<u8>, w: u32, h: u32, stride: u32, format: u32) -> Result<Image> {
    let bgr = match format {
        4..=6 => true,    // RGB32, ARGB32, ARGB32_Premultiplied
        16..=18 => false, // RGBX8888, RGBA8888, RGBA8888_Premultiplied
        f => bail!("unknown pixel format {f}"),
    };
    let opaque = matches!(format, 4 | 16);
    if w == 0 || h == 0 || (stride as u64) < w as u64 * 4 || (raw.len() as u64) < stride as u64 * h as u64 {
        bail!("short picture ({} bytes for {w}×{h})", raw.len());
    }
    if w as u64 * h as u64 * 4 > CAP { bail!("picture too large ({w}×{h})") }
    let row_bytes = w as usize * 4;
    let stride_u = stride as usize;
    let h_u = h as usize;
    if stride_u > row_bytes {
        for y in 0..h_u {
            let src = y * stride_u;
            let dst = y * row_bytes;
            if src != dst {
                raw.copy_within(src..src + row_bytes, dst);
            }
        }
    }
    raw.truncate(row_bytes * h_u);
    if bgr || opaque {
        for p in raw.chunks_exact_mut(4) {
            if bgr {
                p.swap(0, 2);
            }
            if opaque {
                p[3] = 255;
            }
        }
    }
    Ok(Image { w, h, px: raw })
}

#[cfg(test)]
pub(crate) fn convert(raw: &[u8], w: u32, h: u32, stride: u32, format: u32) -> Result<Image> {
    convert_owned(raw.to_vec(), w, h, stride, format)
}

/// area-average down to fit MAX; never scales up
fn shrink(img: &Image) -> Image {
    shrink_to(img, MAX)
}

pub(crate) fn shrink_to(img: &Image, max: (u32, u32)) -> Image {
    let k = (img.w as f64 / max.0 as f64).max(img.h as f64 / max.1 as f64).max(1.0);
    let (w, h) = (((img.w as f64 / k) as u32).max(1), ((img.h as f64 / k) as u32).max(1));
    let mut px = Vec::with_capacity((w as u64 * h as u64 * 4) as usize);
    let span = |i: u32, from: u32, to: u32| {
        let a = (i as u64 * from as u64 / to as u64) as u32;
        a..(((i as u64 + 1) * from as u64 / to as u64) as u32).max(a + 1)
    };
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            let mut n = 0;
            for sy in span(y, img.h, h) {
                for sx in span(x, img.w, w) {
                    let i = ((sy as u64 * img.w as u64 + sx as u64) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += img.px[i + c] as u32;
                    }
                    n += 1;
                }
            }
            px.extend(sum.map(|s| (s / n) as u8));
        }
    }
    Image { w, h, px }
}

pub(crate) fn save(dir: &Path, path: &Path, img: &Image) -> Result<()> {
    let small = shrink(img);
    save_full_owned(dir, path, small)
}

fn unpremultiply_in_place(px: &mut [u8]) {
    // PNG wants straight alpha
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = (*c as u32 * 255 / a).min(255) as u8;
            }
        }
    }
}

fn write_png(dir: &Path, path: &Path, w: u32, h: u32, px: &[u8]) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header()?.write_image_data(px)?;
    Ok(())
}

/// Save `img` as PNG at its full native resolution, mutating `img.px` in-place to avoid cloning 33–128 MiB.
pub(crate) fn save_full_owned(dir: &Path, path: &Path, mut img: Image) -> Result<()> {
    unpremultiply_in_place(&mut img.px);
    write_png(dir, path, img.w, img.h, &img.px)
}

/// Save `img` as PNG at its full native resolution (no downscaling).
pub(crate) fn save_full(dir: &Path, path: &Path, img: &Image) -> Result<()> {
    let mut px = img.px.clone();
    unpremultiply_in_place(&mut px);
    write_png(dir, path, img.w, img.h, &px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_rows_with_padding_become_rgba() {
        // 1×2, stride 8: four bytes of padding per row
        let raw = [1, 2, 3, 255, 9, 9, 9, 9, 4, 5, 6, 255, 9, 9, 9, 9];
        let img = convert(&raw, 1, 2, 8, 6).unwrap();
        assert_eq!(img.px, [3, 2, 1, 255, 6, 5, 4, 255]);
        assert!(convert(&raw, 4, 4, 16, 6).is_err());
    }

    #[test]
    fn big_pictures_shrink_to_fit_and_keep_their_shape() {
        let img = Image { w: 1920, h: 1080, px: vec![200; 1920 * 1080 * 4] };
        let s = shrink(&img);
        assert_eq!((s.w, s.h), (640, 360));
        assert!(s.px.iter().all(|&b| b == 200));
        let small = shrink(&Image { w: 10, h: 10, px: vec![0; 400] });
        assert_eq!((small.w, small.h), (10, 10));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn convert_rgba_keeps_order() {
        let raw = [1, 2, 3, 4];
        let i = convert(&raw, 1, 1, 4, 17).unwrap();
        assert_eq!(i.px, [1, 2, 3, 4]);
    }

    #[test]
    fn convert_opaque_formats_force_alpha() {
        assert_eq!(convert(&[10, 20, 30, 0], 1, 1, 4, 4).unwrap().px, [30, 20, 10, 255]);
        assert_eq!(convert(&[10, 20, 30, 0], 1, 1, 4, 16).unwrap().px, [10, 20, 30, 255]);
        // ARGB32 keeps alpha
        assert_eq!(convert(&[10, 20, 30, 40], 1, 1, 4, 5).unwrap().px, [30, 20, 10, 40]);
    }

    #[test]
    fn convert_rejects_bad_input() {
        assert!(convert(&[0; 4], 1, 1, 4, 99).is_err());
        assert!(convert(&[0; 4], 1, 1, 4, 3).is_err());
        assert!(convert(&[0; 4], 1, 1, 4, 7).is_err());
        assert!(convert(&[0; 4], 1, 1, 4, 19).is_err());
        assert!(convert(&[], 0, 1, 4, 5).is_err());
        assert!(convert(&[], 1, 0, 4, 5).is_err());
        // stride shorter than a row
        assert!(convert(&[0; 8], 2, 1, 4, 5).is_err());
        // buffer shorter than stride * h
        assert!(convert(&[0; 7], 1, 2, 4, 5).is_err());
        // too large
        assert!(convert(&[0; 16], 10000, 10000, 40000, 5).is_err());
    }

    #[test]
    fn convert_last_row_may_omit_padding_only_if_full_stride_present() {
        // 2 rows, stride 8, w 1: needs 16 bytes
        assert!(convert(&[0; 16], 1, 2, 8, 5).is_ok());
        assert!(convert(&[0; 12], 1, 2, 8, 5).is_err());
    }

    #[test]
    fn shrink_never_scales_up() {
        let img = Image { w: 2, h: 2, px: vec![7; 16] };
        let s = shrink(&img);
        assert_eq!((s.w, s.h), (2, 2));
        assert_eq!(s.px, img.px);
    }

    #[test]
    fn shrink_averages() {
        // 1280x800 -> 640x400 (k = 2): each output pixel averages 2 horizontal pixels
        let mut px = Vec::new();
        for _ in 0..800 { for x in 0..1280u32 { let v = if x % 2 == 0 { 0 } else { 100 }; px.extend([v, v, v, 255]); } }
        let s = shrink(&Image { w: 1280, h: 800, px });
        assert_eq!((s.w, s.h), (640, 400));
        assert_eq!(&s.px[..4], &[50, 50, 50, 255]);
    }

    #[test]
    fn shrink_extreme_aspect_stays_nonzero() {
        let s = shrink(&Image { w: 6400, h: 1, px: vec![255; 6400 * 4] });
        assert_eq!((s.w, s.h), (640, 1));
        let s = shrink(&Image { w: 1, h: 4000, px: vec![255; 4000 * 4] });
        assert_eq!((s.w, s.h), (1, 400));
    }

    #[test]
    fn save_writes_png_and_unpremultiplies() {
        let d = std::env::temp_dir().join(format!("kvarts-wmd-th-{}", std::process::id()));
        let f = d.join("a.png");
        // premultiplied 50% alpha: colour 64 -> straight 128
        save(&d, &f, &Image { w: 1, h: 1, px: vec![64, 64, 64, 128] }).unwrap();
        let dec = png::Decoder::new(std::fs::File::open(&f).unwrap());
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size()];
        r.next_frame(&mut buf).unwrap();
        assert_eq!(&buf[..4], &[127, 127, 127, 128]);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn save_keeps_opaque_and_transparent_pixels() {
        let d = std::env::temp_dir().join(format!("kvarts-wmd-th2-{}", std::process::id()));
        let f = d.join("b.png");
        save(&d, &f, &Image { w: 2, h: 1, px: vec![9, 8, 7, 255, 0, 0, 0, 0] }).unwrap();
        let mut r = png::Decoder::new(std::fs::File::open(&f).unwrap()).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size()];
        r.next_frame(&mut buf).unwrap();
        assert_eq!(buf, [9, 8, 7, 255, 0, 0, 0, 0]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
