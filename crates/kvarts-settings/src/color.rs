//! What may be typed into a colour field: HEX, rgb(), hsl(), hsv(), oklch(). Settings store `#rrggbb`. The colour
//! picker is the shell's window (pick.rs); its notations are shell/qml/Kvarts/Controls/colors.js.

pub type Rgb = [u8; 3];

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// h in degrees, s and v in 0..1
fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 60.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [byte(f(5.0)), byte(f(3.0)), byte(f(1.0))]
}

fn byte(x: f32) -> u8 {
    (x * 255.0).round().clamp(0.0, 255.0) as u8
}

fn gamma(x: f32) -> u8 {
    byte(if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 })
}

/// colours outside sRGB are clipped channel by channel
fn from_oklch(light: f32, chroma: f32, hue: f32) -> Rgb {
    let (a, b) = (chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin());
    let l = (light + 0.39633778 * a + 0.21580376 * b).powi(3);
    let m = (light - 0.105561346 * a - 0.06385417 * b).powi(3);
    let s = (light - 0.08948418 * a - 1.2914855 * b).powi(3);
    [
        gamma(4.0767417 * l - 3.3077116 * m + 0.23096993 * s),
        gamma(-1.268438 * l + 2.6097574 * m - 0.3413194 * s),
        gamma(-0.0041960863 * l - 0.7034186 * m + 1.7076147 * s),
    ]
}

/// any of the notations, also `rrggbb` without `#` and a bare `r, g, b`. Alpha is dropped.
pub fn parse(text: &str) -> Option<Rgb> {
    let t = text.trim().to_ascii_lowercase();
    let digits = t.strip_prefix('#').unwrap_or(&t);
    if matches!(digits.len(), 3 | 6 | 8) && digits.bytes().all(|b| b.is_ascii_hexdigit()) && (t.starts_with('#') || digits.len() == 6) {
        let step = if digits.len() == 3 { 1 } else { 2 };
        let at = |i: usize| u8::from_str_radix(&digits[i * step..(i + 1) * step], 16).ok().map(|x| if step == 1 { x * 17 } else { x });
        return Some([at(0)?, at(1)?, at(2)?]);
    }
    let (name, body) = match t.split_once('(') {
        Some((n, rest)) => (n.trim(), rest.strip_suffix(')')?),
        None => ("rgb", t.as_str()),
    };
    // (value, was a percentage)
    let n: Vec<(f32, bool)> = body
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let num = p.trim_end_matches('%').trim_end_matches("deg").trim_end_matches('°');
            num.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| (x, p.ends_with('%')))
        })
        .collect::<Option<_>>()?;
    if !(3..=4).contains(&n.len()) {
        return None;
    }
    let unit = |i: usize| (n[i].0 / 100.0).clamp(0.0, 1.0);
    match name {
        "rgb" | "rgba" => {
            let ch = |i: usize| {
                let x = if n[i].1 { n[i].0 * 2.55 } else { n[i].0 };
                (0.0..=255.0).contains(&x).then(|| x.round() as u8)
            };
            Some([ch(0)?, ch(1)?, ch(2)?])
        }
        "hsv" | "hsb" => Some(from_hsv(n[0].0, unit(1), unit(2))),
        "hsl" | "hsla" => {
            let (s, l) = (unit(1), unit(2));
            let v = l + s * l.min(1.0 - l);
            Some(from_hsv(n[0].0, if v == 0.0 { 0.0 } else { 2.0 * (1.0 - l / v) }, v))
        }
        "oklch" => {
            let l = if n[0].1 { unit(0) } else { n[0].0.clamp(0.0, 1.0) };
            Some(from_oklch(l, n[1].0.max(0.0), n[2].0))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_and_loose_typing() {
        assert_eq!(parse("#F00"), Some([255, 0, 0]));
        assert_eq!(parse("e2342a"), Some([226, 52, 42]));
        assert_eq!(parse("226, 52, 42"), Some([226, 52, 42]));
        assert_eq!(parse("rgba(1 2 3 / 50%)"), Some([1, 2, 3]));
        assert_eq!(parse("hsl(120, 100%, 25%)"), Some([0, 128, 0]));
        assert_eq!(parse("oklch(62.8% 0.2577 29.23)"), Some([255, 0, 0]));
        for bad in ["", "#12", "abc", "rgb(300, 0, 0)", "rgb(1, 2", "cmyk(1,2,3)", "1 2", "nan nan nan"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
