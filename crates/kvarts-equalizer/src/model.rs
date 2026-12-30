//! What the equalizer is set to, and what the two modes do with it. One curve for both: the six points of the simple
//! mode are ordinary bands, so switching modes loses nothing.

use crate::dsp::{self, Coeffs, Kind, MAX};
use kvarts_config::i18n::tr_noop;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// the six places of the simple mode: kind, frequency, width
pub const SLOTS: [(Kind, f64, f64); 6] = [
    (Kind::LowShelf, 60.0, 0.71),
    (Kind::Peak, 150.0, 1.0),
    (Kind::Peak, 400.0, 1.0),
    (Kind::Peak, 1000.0, 1.0),
    (Kind::Peak, 2400.0, 1.0),
    (Kind::HighShelf, 15000.0, 0.71),
];

/// (id, name, gains of the six places); the first is the user's own curve
pub const PRESETS: [(&str, &str, [f64; 6]); 5] = [
    ("mine", tr_noop("My preset"), [0.0; 6]),
    ("flat", tr_noop("No change"), [0.0; 6]),
    ("bass", tr_noop("More bass"), [7.0, 4.0, 0.0, 0.0, 0.0, 1.0]),
    ("voice", tr_noop("Voice in calls"), [-7.0, -4.0, 0.0, 2.5, 4.0, -2.0]),
    ("night", tr_noop("Softer at night"), [-5.0, -2.5, 0.0, 0.0, -2.0, -4.0]),
];

pub const SIMPLE_DB: f64 = 12.0;
pub const PRO_DB: f64 = 15.0;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Band {
    pub kind: Kind,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
    /// which place of the simple mode this band was made for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<usize>,
}

impl Band {
    fn same_sound(&self, o: &Band) -> bool {
        self.kind == o.kind && (self.freq - o.freq).abs() < 0.5 && (self.gain - o.gain).abs() < 0.05 && (self.q - o.q).abs() < 0.005
    }
    pub fn coeffs(&self) -> Coeffs {
        dsp::coeffs(self.kind, self.freq, self.gain, self.q)
    }
    /// does it do anything to the sound
    fn acts(&self) -> bool {
        !self.kind.has_gain() || self.gain.abs() > 0.05
    }
}

fn shaped(gains: &[f64; 6]) -> Vec<Band> {
    SLOTS.iter().enumerate().map(|(i, &(kind, freq, q))| Band { kind, freq, gain: gains[i], q, role: Some(i) }).collect()
}

fn same(a: &[Band], b: &[Band]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same_sound(b))
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Doc {
    pub on: bool,
    pub pro: bool,
    /// B is the side being heard
    pub side_b: bool,
    /// the curve that is heard
    pub bands: Vec<Band>,
    /// "My preset": the last curve the user made
    pub mine: Vec<Band>,
    /// the other side of A/B
    pub other: Vec<Band>,
}

impl Default for Doc {
    fn default() -> Doc {
        let flat = shaped(&[0.0; 6]);
        Doc { on: true, pro: false, side_b: false, bands: flat.clone(), mine: flat.clone(), other: flat }
    }
}

impl Doc {
    pub fn path() -> PathBuf {
        kvarts_config::store::config_dir().join("equalizer.toml")
    }

    pub fn load() -> Doc {
        std::fs::read_to_string(Doc::path()).ok().and_then(|t| toml::from_str::<Doc>(&t).ok()).unwrap_or_default().sane()
    }

    /// written beside and renamed over, so a reader never sees half a file
    pub fn save(&self) -> std::io::Result<()> {
        let p = Doc::path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = p.with_extension(format!("toml.{}", std::process::id()));
        std::fs::write(&tmp, toml::to_string(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, p)
    }

    /// a file edited by hand must not put the filter out of its range
    fn sane(mut self) -> Doc {
        for list in [&mut self.bands, &mut self.mine, &mut self.other] {
            list.truncate(MAX);
            for b in list {
                let num = |v: f64, lo: f64, hi: f64, or: f64| if v.is_finite() { v.clamp(lo, hi) } else { or };
                b.freq = num(b.freq, 20.0, 20000.0, 1000.0);
                b.gain = if b.kind.has_gain() { num(b.gain, -PRO_DB, PRO_DB, 0.0) } else { 0.0 };
                b.q = num(b.q, 0.1, 18.0, 1.0);
                b.role = b.role.filter(|&r| r < SLOTS.len());
            }
        }
        self
    }

    pub fn preset_bands(&self, i: usize) -> Vec<Band> {
        if i == 0 { self.mine.clone() } else { shaped(&PRESETS[i.min(PRESETS.len() - 1)].2) }
    }

    /// the preset the curve is now: a ready one if it is exactly that, else the user's own
    pub fn preset(&self) -> usize {
        (1..PRESETS.len()).find(|&i| same(&self.bands, &self.preset_bands(i))).unwrap_or(0)
    }

    pub fn pick(&mut self, i: usize) {
        self.bands = self.preset_bands(i);
    }

    /// after every change of a band: the curve is the user's own now
    pub fn touched(&mut self) {
        self.mine = self.bands.clone();
    }

    /// the band that stands in a place of the simple mode: made for it and still near it
    pub fn holder(&self, place: usize) -> Option<usize> {
        let f = SLOTS[place].1;
        self.bands.iter().position(|b| b.role == Some(place) && b.kind.has_gain() && (b.freq / f).log2().abs() < 0.6)
    }

    pub fn place_gain(&self, place: usize) -> f64 {
        self.holder(place).map_or(0.0, |i| self.bands[i].gain)
    }

    /// the simple mode moves a point: its band, or a new one if the old one has gone elsewhere
    pub fn set_place(&mut self, place: usize, gain: f64) -> bool {
        let (kind, freq, q) = SLOTS[place];
        let at = match self.holder(place) {
            Some(i) if (self.bands[i].gain - gain).abs() < 0.01 => return false,
            Some(i) => i,
            None => {
                if gain == 0.0 {
                    return false;
                }
                for b in &mut self.bands {
                    if b.role == Some(place) {
                        b.role = None;
                    }
                }
                let new = Band { kind, freq, gain: 0.0, q, role: Some(place) };
                if self.bands.len() < MAX {
                    self.bands.push(new);
                    self.bands.len() - 1
                } else {
                    // no room: the nearest band that is nobody's gives way
                    let far = |b: &Band| (b.freq / freq).ln().abs();
                    let free = (0..self.bands.len()).filter(|&i| self.bands[i].role.is_none() && self.bands[i].kind.has_gain());
                    let Some(i) = free.min_by(|&a, &b| far(&self.bands[a]).total_cmp(&far(&self.bands[b]))) else { return false };
                    self.bands[i] = new;
                    i
                }
            }
        };
        self.bands[at].gain = gain;
        self.touched();
        true
    }

    /// how many bands act on the sound that the simple mode does not show
    pub fn extra(&self) -> usize {
        let held: Vec<usize> = (0..SLOTS.len()).filter_map(|p| self.holder(p)).collect();
        (0..self.bands.len()).filter(|i| !held.contains(i) && self.bands[*i].acts()).count()
    }

    pub fn add(&mut self, freq: f64, gain: f64) -> Option<usize> {
        if self.bands.len() >= MAX {
            return None;
        }
        self.bands.push(Band { kind: Kind::Peak, freq: freq.clamp(20.0, 20000.0).round(), gain: (gain.clamp(-PRO_DB, PRO_DB) * 2.0).round() / 2.0, q: 1.0, role: None });
        self.touched();
        Some(self.bands.len() - 1)
    }

    pub fn flatten(&mut self) {
        for b in &mut self.bands {
            b.gain = 0.0;
        }
        self.touched();
    }

    /// A/B: the other curve is heard, this one waits
    pub fn side(&mut self, b: bool) {
        if b != self.side_b {
            std::mem::swap(&mut self.bands, &mut self.other);
            self.side_b = b;
        }
    }

    /// what the curve does at one frequency, in dB, before the headroom
    #[cfg(test)]
    pub fn response(&self, freq: f64) -> f64 {
        self.bands.iter().map(|b| dsp::response_db(&b.coeffs(), freq)).sum()
    }

    /// how much the whole is lowered so that the highest boost still fits (0 or less), in dB
    pub fn preamp(&self) -> f64 {
        if !self.on {
            return 0.0;
        }
        let k: Vec<Coeffs> = self.bands.iter().map(Band::coeffs).collect();
        let grid = (0..=400).map(|i| 20.0 * 1000f64.powf(i as f64 / 400.0));
        let top = grid.chain(self.bands.iter().map(|b| b.freq)).map(|f| k.iter().map(|k| dsp::response_db(k, f)).sum::<f64>()).fold(0.0, f64::max);
        if top > 0.05 { -(top * 10.0).ceil() / 10.0 } else { 0.0 }
    }

    /// the coefficients of every section of the filter; `solo`: only what lies around that band
    pub fn chain(&self, solo: Option<usize>) -> [Coeffs; MAX] {
        let mut out = [dsp::PASS; MAX];
        if !self.on {
            return out;
        }
        if let Some(b) = solo.and_then(|i| self.bands.get(i)) {
            out[0] = dsp::band_pass(b.freq, b.q.max(1.0));
            return out;
        }
        for (slot, b) in out.iter_mut().zip(&self.bands) {
            *slot = b.coeffs();
        }
        let gain = 10f64.powf(self.preamp() / 20.0);
        for v in &mut out[0][..3] {
            *v *= gain;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_are_told_apart_and_an_edit_is_the_users_own() {
        let mut d = Doc::default();
        assert_eq!(d.preset(), 1);
        d.pick(2);
        assert_eq!(d.preset(), 2);
        assert!(d.set_place(0, 3.0));
        assert_eq!(d.preset(), 0);
        d.pick(3);
        d.pick(0);
        assert_eq!(d.place_gain(0), 3.0);
    }

    #[test]
    fn a_place_keeps_its_band_while_it_is_near_and_makes_a_new_one_after() {
        let mut d = Doc::default();
        d.bands[3].freq = 1400.0;
        assert_eq!(d.holder(3), Some(3));
        d.bands[3].freq = 6000.0;
        d.bands[3].gain = 4.0;
        assert_eq!(d.holder(3), None);
        assert_eq!(d.extra(), 1);
        assert!(d.set_place(3, -2.0));
        assert_eq!((d.bands.len(), d.place_gain(3), d.extra()), (7, -2.0, 1));
        assert_eq!(d.bands[3].gain, 4.0);
    }

    #[test]
    fn a_full_curve_gives_up_a_band_that_is_nobodys() {
        let mut d = Doc::default();
        d.bands[0].role = None;
        d.bands[0].freq = 3000.0;
        while d.add(100.0, 1.0).is_some() {}
        assert_eq!(d.bands.len(), MAX);
        assert!(d.set_place(0, 5.0));
        assert_eq!((d.bands.len(), d.place_gain(0)), (MAX, 5.0));
    }

    #[test]
    fn the_headroom_covers_the_highest_boost_and_off_means_untouched() {
        let mut d = Doc::default();
        assert_eq!(d.preamp(), 0.0);
        assert!(d.chain(None).iter().all(|k| *k == dsp::PASS));
        d.pick(2);
        let pre = d.preamp();
        assert!((0..=400).all(|i| d.response(20.0 * 1000f64.powf(i as f64 / 400.0)) + pre <= 0.001), "{pre}");
        d.on = false;
        assert_eq!(d.preamp(), 0.0);
        assert!(d.chain(None).iter().all(|k| *k == dsp::PASS));
    }

    #[test]
    fn the_file_round_trips_and_wild_numbers_are_tamed() {
        let mut d = Doc::default();
        d.bands[1].gain = 90.0;
        d.bands[1].freq = f64::INFINITY;
        let back = toml::from_str::<Doc>(&toml::to_string(&d).unwrap()).unwrap().sane();
        assert_eq!((back.bands[1].gain, back.bands[1].freq), (PRO_DB, 1000.0));
    }
}
