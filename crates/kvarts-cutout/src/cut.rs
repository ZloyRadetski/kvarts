//! One picture through the net: the answer is a copy of the picture whose alpha is the subject, cached by the
//! picture's path, size and time and the model.

use crate::{Model, cache_dir, fetch, meminfo, models_dir};
use anyhow::{Context, Result, bail};
use image::imageops::{FilterType, resize};
use image::{DynamicImage, GrayImage, ImageReader, RgbaImage};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use std::path::{Path, PathBuf};

/// The side of the square every net looks at.
const SIDE: u32 = 1024;
/// The longer side of the cut-out: more than a 4K screen shows is not worth the disk.
const LARGEST: u32 = 3840;
/// Cut-outs kept; older ones are dropped.
const KEPT: usize = 40;

/// FNV-1a 64 over the picture's bytes: the same picture under another path or time is the same answer,
/// and the value is the same on every run
fn fnv1a(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

fn content_key(path: &Path, len: u64) -> std::io::Result<u64> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = fnv1a(0xcbf29ce484222325, &len.to_le_bytes());
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(h);
        }
        h = fnv1a(h, &buf[..n]);
    }
}

/// What every run of a net over a picture shares: the cache, one run at a time and the memory guard. `make` gets the
/// picture and the weights, and answers with the picture to keep, or none when there is nothing to keep.
pub(crate) fn cached(picture: &Path, model: &Model, make: impl FnOnce(RgbaImage, &Path) -> Result<Option<DynamicImage>>) -> Result<Option<PathBuf>> {
    let meta = std::fs::metadata(picture).context("picture")?;
    let key = content_key(picture, meta.len()).context("picture")?;
    // the maps of depth are pruned on their own: a wallpaper's map never pushes its cut-out from the cache
    let dir = if crate::DEPTH_MODELS.iter().any(|m| m.id == model.id) { cache_dir().join("depth") } else { cache_dir() };
    std::fs::create_dir_all(&dir).context("disk")?;
    let stem = format!("{:016x}-{}", key, model.id);
    let (file, none) = (dir.join(format!("{stem}.png")), dir.join(format!("{stem}.none")));

    // one run at a time: two monitors with one picture share the answer, two models never add up their memory
    let lock = std::fs::File::create(cache_dir().join(".lock")).context("disk")?;
    lock.lock().context("disk")?;
    if file.is_file() {
        return Ok(Some(file));
    }
    if none.is_file() {
        return Ok(None);
    }

    let weights = models_dir().join(model.file);
    if !weights.is_file() || !fetch::runtime().is_file() {
        bail!("missing");
    }
    if meminfo("MemAvailable") < model.needs {
        bail!("memory");
    }
    // if memory runs out all the same, this process is the one to go; and it gives way to what the user does
    let _ = std::fs::write("/proc/self/oom_score_adj", "900");

    let mut image = ImageReader::open(picture).context("picture")?.with_guessed_format().context("picture")?.decode().context("picture")?.to_rgba8();
    if image.width().max(image.height()) > LARGEST {
        let k = LARGEST as f32 / image.width().max(image.height()) as f32;
        image = resize(&image, (image.width() as f32 * k) as u32, (image.height() as f32 * k) as u32, FilterType::Triangle);
    }
    let Some(answer) = make(image, &weights)? else {
        std::fs::write(&none, b"").context("disk")?;
        return Ok(None);
    };
    save(&answer, &file)?;
    prune(&dir);
    Ok(Some(file))
}

pub fn cut(picture: &Path, model: &Model) -> Result<Option<PathBuf>> {
    cached(picture, model, |mut image, weights| {
        let mask = infer(&image, weights, model)?;
        // nothing, or nearly the whole picture, is not a subject
        let covered = mask.pixels().filter(|p| p.0[0] > 127).count() as f32 / (SIDE * SIDE) as f32;
        if !(0.005..=0.9).contains(&covered) {
            return Ok(None);
        }
        let mask = resize(&mask, image.width(), image.height(), FilterType::Triangle);
        for (p, m) in image.pixels_mut().zip(mask.pixels()) {
            p.0[3] = m.0[0];
            // what is cut away does not need its colours, and the file is much smaller without them
            if m.0[0] == 0 {
                p.0 = [0; 4];
            }
        }
        Ok(Some(image.into()))
    })
}

/// The picture at `width` x `height` as the nets read it: one plane per colour, brought to their mean and spread.
/// `full` is the value that counts as white.
pub(crate) fn planes(small: &RgbaImage, full: f32, model: &Model) -> Vec<f32> {
    let size = (small.width() * small.height()) as usize;
    let mut input = vec![0f32; 3 * size];
    for (i, p) in small.pixels().enumerate() {
        for c in 0..3 {
            input[c * size + i] = (p.0[c] as f32 / full - model.mean[c]) / model.std[c];
        }
    }
    input
}

/// One pass through the net: the first `width` x `height` numbers of its first answer.
pub(crate) fn run_net(weights: &Path, width: u32, height: u32, input: Vec<f32>) -> Result<Vec<f32>> {
    let environment = ort::init_from(fetch::runtime()).context("runtime")?.build().context("runtime")?;
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    // without the memory pattern and the arena the large model peaks at half as much
    let mut session = Session::builder(&environment)
        .and_then(|b| Ok(b.with_optimization_level(GraphOptimizationLevel::Level3)?))
        .and_then(|b| Ok(b.with_memory_pattern(false)?))
        .and_then(|b| Ok(b.with_intra_threads((cores / 2).max(1))?))
        .and_then(|b| Ok(b.with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])?))
        .and_then(|mut b| b.commit_from_file(weights))
        .context("runtime")?;
    let tensor = Tensor::from_array(([1, 3, height as usize, width as usize], input)).context("runtime")?;
    let outputs = session.run(ort::inputs![tensor]).context("runtime")?;
    let (_, out) = outputs[0].try_extract_tensor::<f32>().context("runtime")?;
    let size = (width * height) as usize;
    if out.len() < size {
        bail!("runtime");
    }
    Ok(out[..size].to_vec())
}

fn infer(image: &RgbaImage, weights: &Path, model: &Model) -> Result<GrayImage> {
    let small = resize(image, SIDE, SIDE, FilterType::Lanczos3);
    let max = small.pixels().flat_map(|p| &p.0[..3]).copied().max().unwrap_or(0).max(1) as f32;
    let mut y = run_net(weights, SIDE, SIDE, planes(&small, max, model))?;

    if model.sigmoid {
        y.iter_mut().for_each(|v| *v = 1.0 / (1.0 + (-*v).exp()));
    }
    let (lo, hi) = y.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = (hi - lo).max(1e-6);
    GrayImage::from_raw(SIDE, SIDE, y.iter().map(|v| ((v - lo) / span * 255.0) as u8).collect()).context("runtime")
}

/// Under another name first: the desktop never sees half a file.
fn save(image: &DynamicImage, file: &Path) -> Result<()> {
    let part = file.with_extension("part");
    image.save_with_format(&part, image::ImageFormat::Png).context("disk")?;
    std::fs::rename(&part, file).context("disk")
}

fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut old: Vec<_> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in old.into_iter().skip(KEPT) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn fnv_is_stable() {
        assert_eq!(fnv1a(0xcbf29ce484222325, b"a"), 0xaf63dc4c8601ec8c);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-cutout-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fnv_known_vectors() {
        assert_eq!(fnv1a(0xcbf29ce484222325, b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a(0xcbf29ce484222325, b"foobar"), 0x85944171f73967e8);
        // feeding in pieces is the same as feeding at once
        assert_eq!(fnv1a(fnv1a(0xcbf29ce484222325, b"foo"), b"bar"), fnv1a(0xcbf29ce484222325, b"foobar"));
    }

    #[test]
    fn the_key_follows_the_content_not_the_name() {
        let d = tmp("key");
        let (a, b, c) = (d.join("a.png"), d.join("renamed.jpg"), d.join("c.png"));
        std::fs::write(&a, b"same bytes").unwrap();
        std::fs::write(&b, b"same bytes").unwrap();
        std::fs::write(&c, b"other bytes").unwrap();
        let k = |p: &Path| content_key(p, std::fs::metadata(p).unwrap().len()).unwrap();
        assert_eq!(k(&a), k(&b));
        assert_ne!(k(&a), k(&c));
        assert_eq!(k(&a), k(&a), "stable between runs");
        assert_ne!(content_key(&a, 1).unwrap(), content_key(&a, 2).unwrap(), "the length is part of the key");
        assert!(content_key(&d.join("missing"), 0).is_err());
    }

    #[test]
    fn a_big_picture_is_read_in_chunks_and_still_changes_the_key() {
        let d = tmp("big");
        let p = d.join("big.bin");
        let mut data = vec![7u8; (1 << 16) * 3 + 5];
        std::fs::write(&p, &data).unwrap();
        let before = content_key(&p, data.len() as u64).unwrap();
        *data.last_mut().unwrap() ^= 1;
        std::fs::write(&p, &data).unwrap();
        assert_ne!(before, content_key(&p, data.len() as u64).unwrap());
    }

    #[test]
    fn save_leaves_a_png_and_no_part_file() {
        let d = tmp("save");
        let file = d.join("out.png");
        let img = RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 4]));
        save(&img.clone().into(), &file).unwrap();
        assert!(!file.with_extension("part").exists());
        let back = image::open(&file).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (3, 2));
        assert_eq!(back.get_pixel(1, 1).0, [1, 2, 3, 4]);
        assert!(save(&img.clone().into(), &d.join("no/such/dir/x.png")).is_err());
    }

    #[test]
    fn prune_keeps_the_newest_kept_pngs_and_touches_nothing_else() {
        let d = tmp("prune");
        let base = std::time::SystemTime::now() - std::time::Duration::from_secs(10_000);
        for i in 0..KEPT + 5 {
            let p = d.join(format!("{i:03}.png"));
            let f = std::fs::File::create(&p).unwrap();
            f.set_modified(base + std::time::Duration::from_secs(i as u64 * 10)).unwrap();
        }
        std::fs::write(d.join("a.none"), b"").unwrap();
        std::fs::write(d.join(".lock"), b"").unwrap();
        prune(&d);
        let left: Vec<String> = {
            let mut v: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".png")).collect();
            v.sort();
            v
        };
        assert_eq!(left.len(), KEPT);
        assert_eq!(left[0], "005.png", "the five oldest went");
        assert!(d.join("a.none").exists() && d.join(".lock").exists());
        prune(&d);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), KEPT + 2);
        prune(&d.join("missing"));
    }

    #[test]
    fn size_limits_are_sane() {
        assert!(SIDE >= 512 && SIDE.is_power_of_two());
        assert!(LARGEST >= 3840);
        assert!(KEPT >= 10);
    }
}
