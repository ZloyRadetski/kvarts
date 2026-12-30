//! The depth of every point of a picture (Depth Anything V2), as a small grey picture of the same shape: white is near.
//! The desktop's parallax with volume moves the nearer points further.

use crate::{Model, cut};
use anyhow::{Context, Result};
use image::imageops::{FilterType, fast_blur, resize};
use image::{GrayImage, RgbaImage};
use std::path::{Path, PathBuf};

/// The net reads patches of this many pixels: both sides of its input are multiples of it.
const PATCH: u32 = 14;
/// The shorter side the net was taught on, and the most the longer one may take (ultrawide pictures).
const SHORT: u32 = 518;
const LONG: u32 = 1036;
/// The longer side of the map: depth has no detail a screen would miss above this.
const MAP: u32 = 1024;
/// How far the near things are grown over the far ones, in pixels of the net's answer: what stretches when the picture
/// moves is then the background, not the edge of the subject.
const GROW: usize = 6;
/// The spread of the blur over the finished map. A sharp step in depth tears the picture behind an edge into streaks;
/// a soft one only bends it.
const SOFTEN: f32 = 8.0;

/// The size of the net's input for a picture of `width` x `height`.
fn net_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (SHORT as f32 / w.min(h)).min(LONG as f32 / w.max(h));
    let patches = |v: f32| ((v * scale / PATCH as f32).round() as u32).max(1) * PATCH;
    (patches(w), patches(h))
}

/// The net's answer (larger is nearer, on a scale of its own) as 0..255 without its outliers; none when the whole
/// picture is at one distance.
fn levels(answer: &[f32]) -> Option<Vec<u8>> {
    let mut sorted: Vec<f32> = answer.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f32::total_cmp);
    let at = |share: f32| sorted.get(((sorted.len().saturating_sub(1)) as f32 * share) as usize).copied().unwrap_or(0.0);
    let (lo, hi) = (at(0.01), at(0.99));
    if hi - lo <= hi.abs() * 0.05 {
        return None;
    }
    Some(answer.iter().map(|v| ((v - lo) / (hi - lo) * 255.0).clamp(0.0, 255.0) as u8).collect())
}

/// Each pixel takes the nearest of those around it, along the rows and then along the columns.
fn grow(map: &mut [u8], width: usize, height: usize, by: usize) {
    let mut line = Vec::new();
    let mut pass = |map: &mut [u8], start: usize, step: usize, len: usize| {
        line.clear();
        line.extend((0..len).map(|i| map[start + i * step]));
        for i in 0..len {
            let near = &line[i.saturating_sub(by)..(i + by + 1).min(len)];
            map[start + i * step] = near.iter().copied().max().unwrap_or(0);
        }
    };
    for y in 0..height {
        pass(map, y * width, 1, width);
    }
    for x in 0..width {
        pass(map, x, width, height);
    }
}

pub fn depth(picture: &Path, model: &Model) -> Result<Option<PathBuf>> {
    cut::cached(picture, model, |image, weights| Ok(infer(&image, weights, model)?.map(Into::into)))
}

fn infer(image: &RgbaImage, weights: &Path, model: &Model) -> Result<Option<GrayImage>> {
    let (w, h) = net_size(image.width(), image.height());
    let small = resize(image, w, h, FilterType::CatmullRom);
    let answer = cut::run_net(weights, w, h, cut::planes(&small, 255.0, model))?;
    let Some(mut map) = levels(&answer) else { return Ok(None) };
    grow(&mut map, w as usize, h as usize, GROW);
    let map = GrayImage::from_raw(w, h, map).context("runtime")?;
    // the shape of the picture itself again, so that the desktop crops the two alike
    let k = MAP as f32 / image.width().max(image.height()) as f32;
    let side = |v: u32| ((v as f32 * k).round() as u32).max(1);
    Ok(Some(fast_blur(&resize(&map, side(image.width()), side(image.height()), FilterType::Triangle), SOFTEN)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_keeps_the_shape_in_whole_patches() {
        assert_eq!(net_size(2560, 1440), (924, 518));
        assert_eq!(net_size(1440, 2560), (518, 924));
        assert_eq!(net_size(1000, 1000), (518, 518));
        let (w, h) = net_size(5120, 1440);
        assert!(w <= LONG && w % PATCH == 0 && h % PATCH == 0, "{w}x{h}");
        assert_eq!(net_size(10000, 1), (LONG, PATCH), "never a side of nothing");
    }

    #[test]
    fn levels_span_the_scale_and_ignore_outliers() {
        let mut v: Vec<f32> = (0..1000).map(|i| i as f32 / 100.0).collect();
        v[0] = -1000.0;
        v[999] = 1000.0;
        let out = levels(&v).unwrap();
        assert_eq!((out[0], out[999]), (0, 255));
        assert!(out[500] > 100 && out[500] < 160, "{}", out[500]);
    }

    #[test]
    fn one_distance_is_flat() {
        assert!(levels(&[3.0; 100]).is_none());
        assert!(levels(&[]).is_none());
    }

    #[test]
    fn near_things_grow_over_far_ones() {
        let mut map = vec![0u8; 7 * 5];
        map[2 * 7 + 3] = 200;
        grow(&mut map, 7, 5, 1);
        let lit: Vec<usize> = map.iter().enumerate().filter(|(_, v)| **v == 200).map(|(i, _)| i).collect();
        assert_eq!(lit, [9, 10, 11, 16, 17, 18, 23, 24, 25]);
    }
}
