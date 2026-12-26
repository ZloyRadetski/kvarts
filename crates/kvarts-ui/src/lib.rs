//! The Slint half of the one look (docs/STYLE.md). `ui/kit.slint` has the tokens and controls; a window imports it
//! by path and calls [`apply_look!`] when it starts and whenever the theme or the animation settings change.
//! Slint generates its globals into every crate anew, hence a macro and not a function.
use serde_json::Value;

/// `#rgb`, `#rrggbb` or `#rrggbbaa` as (red, green, blue, alpha); anything else is black
pub fn rgba(s: &str) -> (u8, u8, u8, u8) {
    let h = s.trim().trim_start_matches('#');
    if !h.is_ascii() {
        return (0, 0, 0, 255);
    }
    let p = |a: &str| u8::from_str_radix(a, 16).unwrap_or(0);
    match h.len() {
        3 => (p(&h[0..1].repeat(2)), p(&h[1..2].repeat(2)), p(&h[2..3].repeat(2)), 255),
        6 => (p(&h[0..2]), p(&h[2..4]), p(&h[4..6]), 255),
        8 => (p(&h[0..2]), p(&h[2..4]), p(&h[4..6]), p(&h[6..8])),
        _ => (0, 0, 0, 255),
    }
}

/// The three speeds in ms (hover, appear, change) under Settings → Animations; `Anim.ms` in QML does the same.
pub fn speeds(get: &dyn Fn(&str) -> Option<Value>) -> [i64; 3] {
    let on = get("anim.enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let scale = if on { get("anim.scale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 10.0) } else { 0.0 };
    [90.0, 170.0, 210.0].map(|ms: f64| (ms * scale).round() as i64)
}

/// Settings → Colours → Text size, as a factor; `Theme.textScale` in QML does the same.
pub fn text_scale(get: &dyn Fn(&str) -> Option<Value>) -> f32 {
    (get("text.scale").and_then(|v| v.as_f64()).unwrap_or(100.0) / 100.0).clamp(0.9, 1.3) as f32
}

/// `apply_look!(ui, resolved_theme, |key| -> Option<serde_json::Value>)`; `Pal`, `Motion` and `Size` must be in scope.
#[macro_export]
macro_rules! apply_look {
    ($ui:expr, $theme:expr, $get:expr) => {{
        let r = &$theme;
        let p = $ui.global::<Pal>();
        let c = |k: &str| {
            let (r, g, b, a) = $crate::rgba(r.color(k));
            slint::Color::from_argb_u8(a, r, g, b)
        };
        p.set_well(c("well"));
        p.set_sheet(c("sheet"));
        p.set_paper(c("paper"));
        p.set_button(c("button"));
        p.set_raised(c("raised"));
        p.set_line(c("line"));
        p.set_plate(c("plate"));
        p.set_ink(c("ink"));
        p.set_ink_bright(c("ink-bright"));
        p.set_dim(c("dim"));
        p.set_faint(c("faint"));
        p.set_accent(c("accent"));
        p.set_red(c("red"));
        p.set_red_bright(c("red-bright"));
        p.set_gold(c("gold"));
        if let Some(f) = r.fonts.get("ui") {
            p.set_ui(f.as_str().into());
        }
        if let Some(f) = r.fonts.get("mono") {
            p.set_mono(f.as_str().into());
        }
        p.set_radius(*r.shape.get("radius").unwrap_or(&0.0) as f32);
        p.set_cut_corners(*r.shape.get("cut").unwrap_or(&0.0) >= 0.5);
        p.set_latin(*r.shape.get("latin").unwrap_or(&0.0) >= 0.5);
        p.set_border(*r.shape.get("border").unwrap_or(&1.0) as f32);
        let [fast, appear, change] = $crate::speeds(&$get);
        let m = $ui.global::<Motion>();
        m.set_fast(fast);
        m.set_appear(appear);
        m.set_change(change);
        $ui.global::<Size>().set_text($crate::text_scale(&$get));
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn slint_files() -> Vec<PathBuf> {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut out = vec![];
        for c in std::fs::read_dir(crates).unwrap().flatten().filter(|c| c.file_name() != "kvarts-ui") {
            for f in std::fs::read_dir(c.path().join("ui")).into_iter().flatten().flatten() {
                if f.path().extension().is_some_and(|e| e == "slint") {
                    out.push(f.path());
                }
            }
        }
        out
    }

    /// A window that needs another size, speed or colour gets a token in kit.slint. A line that truly must differ
    /// (the white field a QR code is read on) says why in an `// own:` comment.
    #[test]
    fn windows_have_no_sizes_speeds_or_colours_of_their_own() {
        let files = slint_files();
        assert!(files.len() >= 3, "the windows were not found");
        let mut bad = vec![];
        for f in files {
            for (n, l) in std::fs::read_to_string(&f).unwrap().lines().enumerate() {
                let code = l.split("//").next().unwrap_or("");
                let digit_after = |what: &str| code.split(what).skip(1).any(|r| r.trim_start().starts_with(|c: char| c.is_ascii_digit() && c != '0'));
                let hex = code.split('#').skip(1).any(|r| r.chars().take(6).filter(char::is_ascii_hexdigit).count() == 6);
                if !l.contains("// own:") && (digit_after("font-size:") || digit_after("duration:") || hex) {
                    bad.push(format!("{}:{}: {}", f.display(), n + 1, l.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "use the tokens of kit.slint:\n{}", bad.join("\n"));
    }

    #[test]
    fn animations_can_be_slowed_and_switched_off() {
        let with = |on: bool, scale: f64| speeds(&move |k| Some(if k == "anim.enabled" { on.into() } else { scale.into() }));
        assert_eq!(speeds(&|_| None), [90, 170, 210]);
        assert_eq!(with(true, 2.0), [180, 340, 420]);
        assert_eq!(with(false, 2.0), [0, 0, 0]);
    }

    #[test]
    fn colours() {
        assert_eq!(rgba("#fff"), (255, 255, 255, 255));
        assert_eq!(rgba("#0102037f"), (1, 2, 3, 127));
        assert_eq!(rgba("ё"), (0, 0, 0, 255));
    }
}
