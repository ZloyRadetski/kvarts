//! The filters themselves. The same coefficients are drawn in the window and sent to PipeWire, so the curve on the
//! screen is the curve that is heard.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// the rate the filter is made to run at (engine.rs): the coefficients hold for this rate only
pub const RATE: f64 = 48000.0;
/// bands a curve may have; ten so that an AutoEq file fits whole
pub const MAX: usize = 10;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    LowShelf,
    Peak,
    HighShelf,
    HighPass,
    LowPass,
    Notch,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::LowShelf, Kind::Peak, Kind::HighShelf, Kind::HighPass, Kind::LowPass, Kind::Notch];
    /// a cut or a notch removes: it has no gain to set
    pub fn has_gain(self) -> bool {
        matches!(self, Kind::LowShelf | Kind::Peak | Kind::HighShelf)
    }
}

/// b0, b1, b2, a1, a2 with a0 = 1
pub type Coeffs = [f64; 5];
pub const PASS: Coeffs = [1.0, 0.0, 0.0, 0.0, 0.0];

/// Robert Bristow-Johnson's cookbook biquads
pub fn coeffs(kind: Kind, freq: f64, gain: f64, q: f64) -> Coeffs {
    // a flat point is no filter at all, not one that happens to add up to nothing
    if kind.has_gain() && gain == 0.0 {
        return PASS;
    }
    let a = 10f64.powf(gain / 40.0);
    let w = 2.0 * PI * freq / RATE;
    let (s, c) = w.sin_cos();
    let alpha = s / (2.0 * q);
    let shelf = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match kind {
        Kind::Peak => (1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a),
        Kind::LowShelf => (
            a * ((a + 1.0) - (a - 1.0) * c + shelf),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - shelf),
            (a + 1.0) + (a - 1.0) * c + shelf,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - shelf,
        ),
        Kind::HighShelf => (
            a * ((a + 1.0) + (a - 1.0) * c + shelf),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - shelf),
            (a + 1.0) - (a - 1.0) * c + shelf,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - shelf,
        ),
        Kind::HighPass => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
        Kind::LowPass => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
        Kind::Notch => (1.0, -2.0 * c, 1.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
    };
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

/// only what lies around one frequency, at its own level: "listen to this band"
pub fn band_pass(freq: f64, q: f64) -> Coeffs {
    let w = 2.0 * PI * freq / RATE;
    let (s, c) = w.sin_cos();
    let alpha = s / (2.0 * q);
    let a0 = 1.0 + alpha;
    [alpha / a0, 0.0, -alpha / a0, -2.0 * c / a0, (1.0 - alpha) / a0]
}

pub fn response_db(k: &Coeffs, freq: f64) -> f64 {
    let w = 2.0 * PI * freq / RATE;
    let (s1, c1) = w.sin_cos();
    let (s2, c2) = (2.0 * w).sin_cos();
    let (nr, ni) = (k[0] + k[1] * c1 + k[2] * c2, k[1] * s1 + k[2] * s2);
    let (dr, di) = (1.0 + k[3] * c1 + k[4] * c2, k[3] * s1 + k[4] * s2);
    10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).max(1e-9).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peak_has_its_gain_at_its_frequency_and_nothing_far_away() {
        let k = coeffs(Kind::Peak, 1000.0, 6.0, 1.0);
        assert!((response_db(&k, 1000.0) - 6.0).abs() < 0.01);
        assert!(response_db(&k, 30.0).abs() < 0.1);
    }

    #[test]
    fn a_shelf_lifts_its_side_only() {
        let low = coeffs(Kind::LowShelf, 100.0, 8.0, 0.71);
        assert!((response_db(&low, 20.0) - 8.0).abs() < 0.3);
        assert!(response_db(&low, 5000.0).abs() < 0.1);
        let high = coeffs(Kind::HighShelf, 8000.0, -8.0, 0.71);
        assert!((response_db(&high, 20000.0) + 8.0).abs() < 0.3);
        assert!(response_db(&high, 100.0).abs() < 0.1);
    }

    #[test]
    fn a_flat_band_changes_nothing() {
        for kind in [Kind::LowShelf, Kind::Peak, Kind::HighShelf] {
            let k = coeffs(kind, 500.0, 0.0, 1.0);
            for f in [20.0, 500.0, 15000.0] {
                assert!(response_db(&k, f).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn cuts_remove_their_side_and_the_band_pass_keeps_only_the_middle() {
        assert!(response_db(&coeffs(Kind::HighPass, 100.0, 0.0, 0.71), 20.0) < -20.0);
        assert!(response_db(&coeffs(Kind::LowPass, 5000.0, 0.0, 0.71), 18000.0) < -20.0);
        assert!(response_db(&coeffs(Kind::Notch, 1000.0, 0.0, 4.0), 1000.0) < -40.0);
        let solo = band_pass(1000.0, 2.0);
        assert!(response_db(&solo, 1000.0).abs() < 0.01);
        assert!(response_db(&solo, 100.0) < -20.0);
    }
}
