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

/// The line icons of the shell; the windows draw the same ones.
const GLYPHS: &str = include_str!("../../../shell/qml/Kvarts/Controls/glyphs.js");

/// The drawing of a glyph as an SVG file with white lines (`Glyph` of the kit colours it); None: no such name.
pub fn glyph(name: &str) -> Option<String> {
    let body = GLYPHS.lines().find_map(|l| l.trim_start().strip_prefix('"')?.strip_prefix(name)?.strip_prefix("\": \"")?.rsplit_once('"').map(|b| b.0))?;
    Some(format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 16 16' fill='none' stroke='#fff' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'>{}</svg>",
        body.replace('@', "#fff")
    ))
}

/// Gives the `Glyph`s of a window their drawings, each read once. `Glyphs` of the kit must be in scope.
#[macro_export]
macro_rules! draw_glyphs {
    ($ui:expr) => {{
        let read = std::cell::RefCell::new(std::collections::HashMap::<String, slint::Image>::new());
        $ui.global::<Glyphs>().on_draw(move |name| {
            read.borrow_mut()
                .entry(name.to_string())
                .or_insert_with(|| $crate::glyph(&name).and_then(|s| slint::Image::load_from_svg_data(s.as_bytes()).ok()).unwrap_or_default())
                .clone()
        });
    }};
}

/// The three speeds in ms (hover, appear, change) under Settings → Animations; `Anim.ms` in QML does the same.
pub fn speeds(get: &dyn Fn(&str) -> Option<Value>) -> [i64; 3] {
    let on = get("anim.enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let scale = if on { get("anim.scale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 10.0) } else { 0.0 };
    [90.0, 170.0, 210.0].map(|ms: f64| (ms * scale).round() as i64)
}

/// How the highlight runs and menus appear, under Settings → Animations; the QML side reads the same keys in `Glide`
/// and `Fx`.
#[derive(Debug, PartialEq)]
pub struct Moves {
    /// ms of the highlight's way from button to button; 0: it jumps
    pub flow: i64,
    /// ms in which a menu appears
    pub menu: i64,
    /// the menu unrolls, row after row; else it only fades in
    pub unroll: bool,
    pub spring: bool,
}

pub fn moves(get: &dyn Fn(&str) -> Option<Value>) -> Moves {
    let [_, _, change] = speeds(get);
    let flag = |k: &str, unset: bool| get(k).and_then(|v| v.as_bool()).unwrap_or(unset);
    let text = |k: &str| get(k).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
    let less = flag("general.less_motion", false);
    let effect = text("anim.menu");
    // the three speeds tell the scale: a menu has its own length, stretched the same way
    let length = get("anim.menu_ms").and_then(|v| v.as_f64()).unwrap_or(160.0);
    Moves {
        flow: if less || !flag("anim.flow", true) { 0 } else { change },
        menu: if effect == "none" { 0 } else { (length * change as f64 / 210.0).round() as i64 },
        unroll: !less && effect != "fade" && effect != "ink",
        spring: !less && (effect == "spring" || ["OutBack", "OutElastic", "OutBounce"].contains(&text("anim.menu_curve").as_str())),
    }
}

/// Settings → Colours → Text size, as a factor; `Theme.textScale` in QML does the same.
pub fn text_scale(get: &dyn Fn(&str) -> Option<Value>) -> f32 {
    (get("text.scale").and_then(|v| v.as_f64()).unwrap_or(100.0) / 100.0).clamp(0.9, 1.3) as f32
}

/// `apply_look!(ui, resolved_theme, style, |key| -> Option<serde_json::Value>)`; `Pal`, `Motion`, `Size` and `Style` of the
/// kit must be in scope. `style`: `kvarts_config::Style`.
#[macro_export]
macro_rules! apply_look {
    ($ui:expr, $theme:expr, $style:expr, $get:expr) => {{
        let r = &$theme;
        let p = $ui.global::<Pal>();
        let paint = |c: &str| {
            let (r, g, b, a) = $crate::rgba(c);
            slint::Color::from_argb_u8(a, r, g, b)
        };
        let c = |k: &str| paint(r.color(k));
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
        p.set_accent_ink(c("accent-ink"));
        p.set_accent_soft(c("accent-soft"));
        p.set_accent_soft_ink(c("accent-soft-ink"));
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
        let (s, look) = (&$style, $ui.global::<Style>());
        let px = |k: &str| s.num(k) as f32;
        look.set_slider_track(px("part.slider.track"));
        look.set_slider_ticks(s.flag("part.slider.ticks"));
        look.set_slider_gap(px("part.slider.gap").max(2.0));
        look.set_slider_round(s.flag("part.slider.round"));
        look.set_slider_fill(paint(s.text("part.slider.fill")));
        look.set_slider_line(paint(s.text("part.slider.line")));
        look.set_slider_rest(paint(s.text("part.slider.off.line")));
        look.set_slider_thumb(s.text("part.slider.thumb").into());
        look.set_slider_thumb_size(px("part.slider.thumb_size"));
        look.set_slider_thumb_size_hover(px("part.slider.hover.thumb_size"));
        look.set_slider_thumb_width(px("part.slider.thumb_width"));
        look.set_slider_split(px("part.slider.split"));
        look.set_slider_thumb_color(paint(s.text("part.slider.thumb_color")));
        look.set_slider_lens(s.flag("part.slider.lens"));
        look.set_button_fill(paint(s.text("part.button.fill")));
        look.set_button_line(paint(s.text("part.button.line")));
        look.set_button_text(paint(s.text("part.button.text")));
        look.set_button_radius(px("part.button.radius"));
        look.set_button_opacity(px("part.button.opacity"));
        look.set_button_hover_fill(paint(s.text("part.button.hover.fill")));
        look.set_button_hover_line(paint(s.text("part.button.hover.line")));
        look.set_button_hover_text(paint(s.text("part.button.hover.text")));
        look.set_button_press_fill(paint(s.text("part.button.press.fill")));
        look.set_button_on_fill(paint(s.text("part.button.on.fill")));
        look.set_button_on_line(paint(s.text("part.button.on.line")));
        look.set_button_on_text(paint(s.text("part.button.on.text")));
        look.set_button_off_opacity(px("part.button.off.opacity"));
        look.set_quiet_fill(paint(s.text("part.quiet.fill")));
        look.set_quiet_line(paint(s.text("part.quiet.line")));
        look.set_quiet_text(paint(s.text("part.quiet.text")));
        look.set_quiet_hover_fill(paint(s.text("part.quiet.hover.fill")));
        look.set_quiet_hover_line(paint(s.text("part.quiet.hover.line")));
        look.set_quiet_hover_text(paint(s.text("part.quiet.hover.text")));
        look.set_quiet_press_fill(paint(s.text("part.quiet.press.fill")));
        look.set_toggle_width(px("part.toggle.width"));
        look.set_toggle_height(px("part.toggle.height"));
        look.set_toggle_radius(px("part.toggle.radius"));
        look.set_toggle_fill(paint(s.text("part.toggle.fill")));
        look.set_toggle_line(paint(s.text("part.toggle.line")));
        look.set_toggle_knob(px("part.toggle.knob"));
        look.set_toggle_knob_width(px("part.toggle.knob_width"));
        look.set_toggle_lens(s.flag("part.toggle.lens"));
        look.set_toggle_knob_radius(px("part.toggle.knob_radius"));
        look.set_toggle_knob_color(paint(s.text("part.toggle.knob_color")));
        look.set_toggle_on_fill(paint(s.text("part.toggle.on.fill")));
        look.set_toggle_on_line(paint(s.text("part.toggle.on.line")));
        look.set_toggle_on_knob(px("part.toggle.on.knob"));
        look.set_label_caps(s.flag("part.label.caps"));
        look.set_label_track(px("part.label.track"));
        look.set_toggle_mark(s.flag("part.toggle.mark"));
        look.set_toggle_on_knob_color(paint(s.text("part.toggle.on.knob_color")));
        look.set_tabs_fill(paint(s.text("part.tabs.fill")));
        look.set_tabs_line(paint(s.text("part.tabs.line")));
        look.set_tabs_radius(px("part.tabs.radius"));
        look.set_tabs_plate(paint(s.text("part.tabs.plate")));
        look.set_tabs_plate_radius(px("part.tabs.plate_radius"));
        look.set_tabs_text(paint(s.text("part.tabs.text")));
        look.set_tabs_hover_plate(paint(s.text("part.tabs.hover.plate")));
        look.set_tabs_hover_text(paint(s.text("part.tabs.hover.text")));
        look.set_tabs_press_plate(paint(s.text("part.tabs.press.plate")));
        look.set_tabs_on_plate(paint(s.text("part.tabs.on.plate")));
        look.set_tabs_on_plate_line(paint(s.text("part.tabs.on.plate_line")));
        look.set_tabs_on_plate_width(px("part.tabs.on.plate_width"));
        look.set_tabs_on_text(paint(s.text("part.tabs.on.text")));
        look.set_tabs_lens(s.flag("part.tabs.lens"));
        look.set_field_fill(paint(s.text("part.field.fill")));
        look.set_field_line(paint(s.text("part.field.line")));
        look.set_field_radius(px("part.field.radius"));
        look.set_field_text(paint(s.text("part.field.text")));
        look.set_field_hint(paint(s.text("part.field.hint")));
        look.set_field_hover_fill(paint(s.text("part.field.hover.fill")));
        look.set_field_hover_line(paint(s.text("part.field.hover.line")));
        look.set_field_focus_fill(paint(s.text("part.field.focus.fill")));
        look.set_field_focus_line(paint(s.text("part.field.focus.line")));
        look.set_row_fill(paint(s.text("part.row.fill")));
        look.set_row_radius(px("part.row.radius"));
        look.set_row_text(paint(s.text("part.row.text")));
        look.set_row_hover_fill(paint(s.text("part.row.hover.fill")));
        look.set_row_hover_text(paint(s.text("part.row.hover.text")));
        look.set_row_press_fill(paint(s.text("part.row.press.fill")));
        look.set_row_on_fill(paint(s.text("part.row.on.fill")));
        look.set_row_on_text(paint(s.text("part.row.on.text")));
        look.set_tile_fill(paint(s.text("part.tile.fill")));
        look.set_tile_line(paint(s.text("part.tile.line")));
        look.set_tile_line_width(px("part.tile.line_width"));
        look.set_tile_text(paint(s.text("part.tile.text")));
        look.set_tile_hover_text(paint(s.text("part.tile.hover.text")));
        look.set_tile_on_text(paint(s.text("part.tile.on.text")));
        look.set_tile_radius(px("part.tile.radius"));
        look.set_tile_hover_fill(paint(s.text("part.tile.hover.fill")));
        look.set_tile_hover_line(paint(s.text("part.tile.hover.line")));
        look.set_tile_press_fill(paint(s.text("part.tile.press.fill")));
        look.set_tile_on_fill(paint(s.text("part.tile.on.fill")));
        look.set_tile_on_line(paint(s.text("part.tile.on.line")));
        look.set_tile_on_line_width(px("part.tile.on.line_width"));
        look.set_tag_fill(paint(s.text("part.tag.fill")));
        look.set_tag_line(paint(s.text("part.tag.line")));
        look.set_tag_radius(px("part.tag.radius"));
        look.set_tag_text(paint(s.text("part.tag.text")));
        look.set_section_card(s.text("part.section.form") == "card");
        look.set_section_fill(paint(s.text("part.section.fill")));
        look.set_section_line(paint(s.text("part.section.line")));
        look.set_section_radius(px("part.section.radius"));
        look.set_section_side(px("part.section.side"));
        look.set_section_pad(px("part.section.pad"));
        look.set_section_split(px("part.section.split"));
        look.set_wave_strength(px("part.wave.strength"));
        look.set_wave_time(s.num("part.wave.ms") as i64);
        look.set_section_gap(px("part.section.gap"));
        look.set_nav_list(s.text("part.nav.form") == "list");
        look.set_nav_plate(paint(s.text("part.nav.plate")));
        look.set_nav_plate_line(paint(s.text("part.nav.plate_line")));
        look.set_nav_fill(paint(s.text("part.nav.fill")));
        look.set_nav_text(paint(s.text("part.nav.text")));
        look.set_nav_plate_radius(px("part.nav.plate_radius"));
        look.set_nav_radius(px("part.nav.radius"));
        look.set_nav_hover_fill(paint(s.text("part.nav.hover.fill")));
        look.set_nav_hover_text(paint(s.text("part.nav.hover.text")));
        look.set_nav_press_fill(paint(s.text("part.nav.press.fill")));
        look.set_nav_on_fill(paint(s.text("part.nav.on.fill")));
        look.set_nav_on_text(paint(s.text("part.nav.on.text")));
        look.set_page_plain(s.text("part.page.form") == "plain");
        look.set_tint_blue(paint(s.text("part.tint.blue")));
        look.set_tint_green(paint(s.text("part.tint.green")));
        look.set_tint_orange(paint(s.text("part.tint.orange")));
        look.set_tint_yellow(paint(s.text("part.tint.yellow")));
        look.set_tint_red(paint(s.text("part.tint.red")));
        look.set_tint_pink(paint(s.text("part.tint.pink")));
        look.set_tint_purple(paint(s.text("part.tint.purple")));
        look.set_tint_teal(paint(s.text("part.tint.teal")));
        look.set_tint_grey(paint(s.text("part.tint.grey")));
        look.set_tint_text(paint(s.text("part.tint.text")));
        look.set_tint_radius(px("part.tint.radius"));
        look.set_scroll_track(px("part.scroll.track"));
        look.set_scroll_fill(paint(s.text("part.scroll.fill")));
        look.set_scroll_round(s.flag("part.scroll.round"));
        look.set_menu_fill(paint(s.text("material.menu.tint")));
        look.set_menu_line(paint(s.text("material.menu.line")));
        look.set_menu_radius(px("material.menu.radius"));
        look.set_window_fill(paint(s.text("material.window.tint")));
        look.set_window_line(paint(s.text("material.window.line")));
        look.set_window_radius(px("material.window.radius"));
        look.set_tip_fill(paint(s.text("material.tip.tint")));
        look.set_tip_line(paint(s.text("material.tip.line")));
        look.set_tip_radius(px("material.tip.radius"));
        p.set_shade(paint(s.text("part.shade.fill")));
        p.set_r_tile(p.get_radius() * px("size.r_tile"));
        p.set_r_ctl(p.get_radius() * px("size.r_ctl"));
        p.set_r_tag(p.get_radius() * px("size.r_tag"));
        p.set_r_toggle(p.get_radius() * px("size.r_toggle"));
        let [fast, appear, change] = $crate::speeds(&$get);
        let m = $ui.global::<Motion>();
        m.set_fast(fast);
        m.set_appear(appear);
        m.set_change(change);
        let moves = $crate::moves(&$get);
        m.set_flow(moves.flow);
        m.set_menu(moves.menu);
        m.set_menu_unroll(moves.unroll);
        m.set_menu_spring(moves.spring);
        let size = $ui.global::<Size>();
        size.set_text($crate::text_scale(&$get));
        size.set_s1(px("size.s1"));
        size.set_s2(px("size.s2"));
        size.set_s3(px("size.s3"));
        size.set_s4(px("size.s4"));
        size.set_s5(px("size.s5"));
        size.set_ctl_base(px("size.control"));
        size.set_item_base(px("size.item"));
        size.set_line_base(px("size.row"));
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
    fn the_highlight_and_menus_follow_the_animation_settings() {
        let with = |set: &'static [(&'static str, &'static str)]| {
            moves(&move |k| set.iter().find(|s| s.0 == k).map(|s| serde_json::from_str(s.1).unwrap()))
        };
        assert_eq!(with(&[]), Moves { flow: 210, menu: 160, unroll: true, spring: false });
        assert_eq!(with(&[("anim.scale", "2.0"), ("anim.menu_curve", "\"OutBack\"")]), Moves { flow: 420, menu: 320, unroll: true, spring: true });
        assert_eq!(with(&[("anim.enabled", "false")]).flow, 0);
        assert_eq!(with(&[("anim.enabled", "false")]).menu, 0);
        assert_eq!(with(&[("anim.flow", "false")]).flow, 0);
        assert_eq!(with(&[("anim.menu", "\"none\"")]).menu, 0);
        assert_eq!(with(&[("general.less_motion", "true"), ("anim.menu_curve", "\"OutBack\"")]), Moves { flow: 0, menu: 160, unroll: false, spring: false });
    }

    #[test]
    fn a_glyph_is_found_by_its_whole_name() {
        assert!(glyph("page-wifi").unwrap().contains("M8 13.2h.01"));
        assert!(!glyph("kind-folder").unwrap().contains('@'));
        assert_eq!(glyph("page"), None);
        assert_eq!(glyph(""), None);
    }

    #[test]
    fn colours() {
        assert_eq!(rgba("#fff"), (255, 255, 255, 255));
        assert_eq!(rgba("#0102037f"), (1, 2, 3, 127));
        assert_eq!(rgba("ё"), (0, 0, 0, 255));
    }
}
