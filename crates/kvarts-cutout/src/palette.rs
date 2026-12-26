//! The colours of a picture and how bright it is from place to place, for widgets on the wallpaper: a small picture is counted in 16×16×16 buckets.
//! Nothing here touches the net; it is cheap, so nothing is cached.

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::Path;

fn hex(c: [f32; 3]) -> String {
    let b = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

fn luma(c: [f32; 3]) -> f32 {
    (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0
}

/// 0..1: how far from grey
fn saturation(c: [f32; 3]) -> f32 {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if hi <= 0.0 { 0.0 } else { (hi - lo) / hi }
}

/// `dominant` (the biggest group), `accent` (the group that is both big and vivid; the dominant one when the
/// picture is grey), `light` and `dark` (the average of the lightest and of the darkest tenth)
pub fn of_pixels(pixels: &[[u8; 3]]) -> Option<Value> {
    if pixels.is_empty() {
        return None;
    }
    // bucket -> (count, sum r, sum g, sum b)
    let mut buckets = vec![(0u32, 0f32, 0f32, 0f32); 4096];
    for p in pixels {
        let i = ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
        let b = &mut buckets[i];
        b.0 += 1;
        b.1 += p[0] as f32;
        b.2 += p[1] as f32;
        b.3 += p[2] as f32;
    }
    let mean = |b: &(u32, f32, f32, f32)| [b.1 / b.0 as f32, b.2 / b.0 as f32, b.3 / b.0 as f32];
    let used: Vec<[f32; 3]> = buckets.iter().filter(|b| b.0 > 0).map(mean).collect();
    let counts: Vec<u32> = buckets.iter().filter(|b| b.0 > 0).map(|b| b.0).collect();
    let dominant = (0..used.len()).max_by_key(|&i| counts[i]).map(|i| used[i])?;
    // vivid and neither black nor white
    let score = |i: usize| {
        let (c, s, l) = (counts[i] as f32, saturation(used[i]), luma(used[i]));
        if s < 0.25 || !(0.12..=0.92).contains(&l) { 0.0 } else { c * s * s }
    };
    let accent = (0..used.len()).max_by(|&a, &b| score(a).total_cmp(&score(b))).filter(|&i| score(i) > 0.0).map(|i| used[i]).unwrap_or(dominant);
    let mut sorted: Vec<[f32; 3]> = pixels.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    sorted.sort_by(|a, b| luma(*a).total_cmp(&luma(*b)));
    let tenth = (sorted.len() / 10).max(1);
    let avg = |s: &[[f32; 3]]| {
        let n = s.len() as f32;
        [s.iter().map(|c| c[0]).sum::<f32>() / n, s.iter().map(|c| c[1]).sum::<f32>() / n, s.iter().map(|c| c[2]).sum::<f32>() / n]
    };
    Some(json!({
        "dominant": hex(dominant), "accent": hex(accent),
        "light": hex(avg(&sorted[sorted.len() - tenth..])), "dark": hex(avg(&sorted[..tenth])),
    }))
}

/// the side of the grid of `tones`
const GRID: u32 = 32;

/// how bright each part of the picture is (0..255), by rows of `GRID` cells each way
fn tones(image: &image::DynamicImage) -> Vec<u8> {
    let small = image.thumbnail_exact(GRID, GRID).to_rgb8();
    small.pixels().map(|p| (luma([p[0] as f32, p[1] as f32, p[2] as f32]) * 255.0).round() as u8).collect()
}

pub fn palette(picture: &Path) -> Result<Value> {
    let image = image::open(picture).with_context(|| format!("read {}", picture.display()))?;
    let small = image.thumbnail(64, 64).to_rgb8();
    let pixels: Vec<[u8; 3]> = small.pixels().map(|p| p.0).collect();
    let mut answer = of_pixels(&pixels).context("empty picture")?;
    answer["size"] = json!([image.width(), image.height()]);
    answer["tones"] = json!(tones(&image));
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_say_where_the_picture_is_bright() {
        let image = image::RgbImage::from_fn(200, 100, |x, _| if x < 100 { image::Rgb([0, 0, 0]) } else { image::Rgb([255, 255, 255]) });
        let t = tones(&image.into());
        assert_eq!(t.len(), 1024);
        assert_eq!((t[0], t[31], t[1023 - 31], t[1023]), (0, 255, 0, 255));
    }

    #[test]
    fn the_biggest_group_dominates_and_the_vivid_one_is_the_accent() {
        // mostly grey, a little red
        let mut px = vec![[100u8, 100, 100]; 90];
        px.extend(vec![[220u8, 30, 30]; 10]);
        let p = of_pixels(&px).unwrap();
        assert_eq!(p["dominant"], "#646464");
        assert_eq!(p["accent"], "#dc1e1e");
    }

    #[test]
    fn a_grey_picture_has_the_dominant_colour_as_accent() {
        let px = vec![[128u8, 128, 128]; 50];
        let p = of_pixels(&px).unwrap();
        assert_eq!(p["accent"], p["dominant"]);
        assert_eq!(p["light"], "#808080");
    }

    #[test]
    fn light_and_dark_are_the_ends_of_the_range() {
        let mut px = vec![[0u8, 0, 0]; 10];
        px.extend(vec![[255u8, 255, 255]; 10]);
        let p = of_pixels(&px).unwrap();
        assert_eq!((p["dark"].as_str(), p["light"].as_str()), (Some("#000000"), Some("#ffffff")));
        assert!(of_pixels(&[]).is_none());
    }
}
