//! The spectrum of everything the system plays (the monitor of the default output, which follows a change of
//! output by itself), for widgets such as the sound bar.
//!
//!   kvarts-spectrum        one line of JSON about 30 times a second: {"b": [64 levels 0..1000, low to high], "p": peak 0..1000}
//!   kvarts-spectrum --of <node>   the same of what one node puts out (the equalizer's window, behind its curve)
//!
//! The shell starts it when a widget asks and stops it when none does (SIGTERM; the audio child dies with it).
//! Sound is taken by `pw-record` (a monitor stream of the default sink), so the machine needs nothing but PipeWire.

use anyhow::{Context, Result};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const RATE: usize = 44100;
const FFT: usize = 2048;
/// samples between two lines: 30 a second (that is all the eye and the shell use; every line costs a parse and a redraw)
const HOP: usize = RATE / 30;
pub const BANDS: usize = 64;
const LOW_HZ: f32 = 40.0;
const HIGH_HZ: f32 = 16000.0;
/// the level that is drawn as silence, in dB below full scale
const FLOOR_DB: f32 = 75.0;

/// in-place radix-2 FFT of `re`/`im` (length a power of two)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// the bin range of every band: log-spaced from LOW_HZ to HIGH_HZ, each at least one bin wide
fn band_edges() -> Vec<(usize, usize)> {
    let hz = |i: usize| LOW_HZ * (HIGH_HZ / LOW_HZ).powf(i as f32 / BANDS as f32);
    let bin = |f: f32| (f * FFT as f32 / RATE as f32).round() as usize;
    let mut last = bin(LOW_HZ).max(1);
    (0..BANDS)
        .map(|i| {
            let lo = last.max(bin(hz(i)));
            let hi = bin(hz(i + 1)).max(lo + 1).min(FFT / 2);
            last = hi;
            (lo.min(FFT / 2 - 1), hi.max(lo.min(FFT / 2 - 1) + 1))
        })
        .collect()
}

fn analyse_ring(hist: &[f32; FFT], pos: usize, hann: &[f32], edges: &[(usize, usize)], re: &mut [f32; FFT], im: &mut [f32; FFT], out: &mut [f32; BANDS]) {
    let tail = FFT - pos;
    for i in 0..tail {
        re[i] = hist[pos + i] * hann[i];
    }
    for i in 0..pos {
        re[tail + i] = hist[i] * hann[tail + i];
    }
    im.fill(0.0);
    fft(re, im);
    // a full-scale sine gives magnitude FFT/4 with a Hann window
    let norm = 4.0 / FFT as f32;
    for (slot, &(lo, hi)) in out.iter_mut().zip(edges.iter()) {
        let m = (lo..hi).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * norm).fold(0.0f32, f32::max);
        *slot = ((20.0 * m.max(1e-9).log10() + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0);
    }
}

/// levels 0..1 of the last FFT samples (a full window)
pub fn analyse(window: &[f32], hann: &[f32], edges: &[(usize, usize)]) -> Vec<f32> {
    let mut re = [0.0f32; FFT];
    let mut im = [0.0f32; FFT];
    let mut out = [0.0f32; BANDS];
    for (i, (&s, &w)) in window.iter().zip(hann).enumerate().take(FFT) {
        re[i] = s * w;
    }
    fft(&mut re, &mut im);
    let norm = 4.0 / FFT as f32;
    for (slot, &(lo, hi)) in out.iter_mut().zip(edges.iter()) {
        let m = (lo..hi).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * norm).fold(0.0f32, f32::max);
        *slot = ((20.0 * m.max(1e-9).log10() + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0);
    }
    out.to_vec()
}

fn main() -> Result<()> {
    let mut cmd = Command::new("pw-record");
    // `-a`: raw samples; without it pw-record writes an AU container (a header, and big-endian samples)
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        // without `dont-fallback` a node that is not there would give the microphone instead
        ["--of", node] => cmd.args(["-a", "--target", node, "-P", "node.dont-fallback=true", "-P", "node.name=kvarts-spectrum-of"]),
        [] => cmd.args(["-a", "-P", "stream.capture.sink=true", "-P", "node.name=kvarts-spectrum"]),
        _ => anyhow::bail!("usage: kvarts-spectrum [--of <node>]"),
    };
    cmd.args(["--rate", "44100", "--channels", "1", "--format", "s16", "--latency", "33ms", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // when this program goes (the shell stops it), the recorder goes too
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let mut child = cmd.spawn().context("pw-record is not installed")?;
    let mut pipe = child.stdout.take().context("no pipe")?;

    let hann: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos()).collect();
    let edges = band_edges();
    let mut hist = [0.0f32; FFT];
    let mut pos = 0usize;
    let mut re = [0.0f32; FFT];
    let mut im = [0.0f32; FFT];
    let mut b = [0.0f32; BANDS];
    let mut buf = vec![0u8; 8192];
    let mut carry: Vec<u8> = vec![];
    let mut fresh = 0usize;
    let mut peak = 0.0f32;
    let out = std::io::stdout();
    let mut out = out.lock();
    let mut line = String::with_capacity(400);
    let mut was_silent = false;
    loop {
        let n = pipe.read(&mut buf)?;
        if n == 0 {
            break;
        }
        carry.extend_from_slice(&buf[..n]);
        let whole = carry.len() / 2 * 2;
        for pair in carry[..whole].chunks_exact(2) {
            let s = i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0;
            hist[pos] = s;
            pos = (pos + 1) & (FFT - 1);
            peak = peak.max(s.abs());
            fresh += 1;
            if fresh >= HOP {
                fresh = 0;
                // skip the FFT completely while already silent (the shell treats a quiet pipe as silence anyway)
                if peak < 1e-4 && was_silent {
                    peak = 0.0;
                    continue;
                }
                analyse_ring(&hist, pos, &hann, &edges, &mut re, &mut im, &mut b);
                let silent = peak < 1e-4 && b.iter().all(|v| *v == 0.0);
                if silent && was_silent {
                    peak = 0.0;
                    continue;
                }
                was_silent = silent;
                line.clear();
                line.push_str("{\"b\":[");
                for (i, v) in b.iter().enumerate() {
                    if i > 0 {
                        line.push(',');
                    }
                    let _ = write!(line, "{}", (v * 1000.0).round() as u32);
                }
                let _ = write!(line, "],\"p\":{}}}\n", (peak * 1000.0).round() as u32);
                if out.write_all(line.as_bytes()).and_then(|()| out.flush()).is_err() {
                    let _ = child.kill();
                    return Ok(());
                }
                peak = 0.0;
            }
        }
        carry.drain(..whole);
    }
    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32) -> Vec<f32> {
        (0..FFT).map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / RATE as f32).sin()).collect()
    }
    fn hann() -> Vec<f32> {
        (0..FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos()).collect()
    }

    #[test]
    fn the_bands_cover_the_range_without_gaps_or_going_back() {
        let e = band_edges();
        assert_eq!(e.len(), BANDS);
        for w in e.windows(2) {
            assert!(w[1].0 >= w[0].0 && w[0].1 > w[0].0, "{w:?}");
        }
        assert!(e.last().unwrap().1 <= FFT / 2);
    }

    #[test]
    fn a_tone_lights_its_band_and_silence_is_dark() {
        let e = band_edges();
        let lit = analyse(&sine(1000.0), &hann(), &e);
        let top = lit.iter().cloned().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        // 1 kHz is about 60% of the way up a log scale from 40 Hz to 16 kHz
        let at = (1000.0f32 / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln() * BANDS as f32;
        assert!((top.0 as f32 - at).abs() <= 2.0, "band {} not near {at}", top.0);
        assert!(top.1 > 0.9, "{}", top.1);
        assert!(analyse(&vec![0.0; FFT], &hann(), &e).iter().all(|v| *v == 0.0));
    }
}
