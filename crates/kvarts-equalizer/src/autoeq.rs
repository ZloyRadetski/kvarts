//! Headphone curves in the text form AutoEq and Equalizer APO write:
//! `Filter 1: ON PK Fc 105 Hz Gain -3.5 dB Q 0.70`. Their preamp line is not taken: the headroom is our own.

use crate::{
    dsp::{Kind, MAX},
    model::{Band, PRO_DB},
};

/// the bands, and how many more did not fit
pub fn parse(text: &str) -> Option<(Vec<Band>, usize)> {
    let mut bands = Vec::new();
    let mut over = 0;
    for line in text.lines() {
        let Some((head, rest)) = line.trim().split_once(':') else { continue };
        if !head.starts_with("Filter") {
            continue;
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let [on, kind, ..] = words[..] else { continue };
        if on != "ON" {
            continue;
        }
        let kind = match kind {
            "PK" | "PEQ" => Kind::Peak,
            "LS" | "LSC" | "LSQ" => Kind::LowShelf,
            "HS" | "HSC" | "HSQ" => Kind::HighShelf,
            "HP" | "HPQ" => Kind::HighPass,
            "LP" | "LPQ" => Kind::LowPass,
            "NO" | "NOTCH" => Kind::Notch,
            _ => continue,
        };
        let after = |key: &str| words.iter().position(|w| *w == key).and_then(|i| words.get(i + 1)).and_then(|v| v.replace(',', ".").parse::<f64>().ok()).filter(|v| v.is_finite());
        let Some(freq) = after("Fc") else { continue };
        if bands.len() == MAX {
            over += 1;
            continue;
        }
        bands.push(Band {
            kind,
            freq: freq.clamp(20.0, 20000.0),
            gain: if kind.has_gain() { after("Gain").unwrap_or(0.0).clamp(-PRO_DB, PRO_DB) } else { 0.0 },
            q: after("Q").unwrap_or(0.71).clamp(0.1, 18.0),
            role: None,
        });
    }
    (!bands.is_empty()).then_some((bands, over))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_autoeq_file_is_read_and_other_text_is_not() {
        let text = "Preamp: -6.2 dB\nFilter 1: ON LSC Fc 105 Hz Gain -3.5 dB Q 0.70\nFilter 2: OFF PK Fc 200 Hz Gain 2 dB Q 1\nFilter 3: ON PK Fc 2000,5 Hz Gain 99 dB Q 1.41\nFilter 4: ON HP Fc 20 Hz\n";
        let (b, over) = parse(text).unwrap();
        assert_eq!((b.len(), over), (3, 0));
        assert_eq!((b[0].kind, b[0].freq, b[0].gain, b[0].q), (Kind::LowShelf, 105.0, -3.5, 0.7));
        assert_eq!((b[1].freq, b[1].gain), (2000.5, PRO_DB));
        assert_eq!((b[2].kind, b[2].gain), (Kind::HighPass, 0.0));
        assert!(parse("just some notes: nothing here").is_none());
    }

    #[test]
    fn what_does_not_fit_is_counted() {
        let text: String = (0..MAX + 2).map(|i| format!("Filter {i}: ON PK Fc 100 Hz Gain 1 dB Q 1\n")).collect();
        let (b, over) = parse(&text).unwrap();
        assert_eq!((b.len(), over), (MAX, 2));
    }
}
