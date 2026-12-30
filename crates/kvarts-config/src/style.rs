//! The style of the parts: one `style.toml` of a rice says how a slider, a button or a menu looks, and everything that draws
//! one (the shell, the Slint windows, Qt and GTK programs, KWin) takes the same numbers from here.
//!
//! `KEYS` says what may be written and within which limits, `rices/kvarts/style.toml` (built in as well) gives every key a
//! value, so nothing has to have a default of its own. Lowest first: built in, the rice `kvarts`, the chosen rice, the
//! user's own `style.*` settings.
use crate::theme::Resolved;
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;

pub const FILE: &str = "style.toml";
const BUILT_IN: &str = include_str!("../../../rices/kvarts/style.toml");

/// what a part can be in beside at rest
pub const STATES: [&str; 5] = ["hover", "press", "focus", "off", "on"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// between the two, in pixels or as a share
    Num(f64, f64),
    Flag,
    /// a colour: a name of the theme, `name@per cent`, a hex value or `none`
    Paint,
    One(&'static [&'static str]),
    /// an SVG of the rice for the plate of the part, "" for none ([`crate::parts`])
    Picture,
    /// how much of each side of the picture keeps its shape: one number, or left, top, right and bottom
    Slice,
    /// QML of the rice that draws the part, "" for none. Not per state, and only a rice may say it.
    Code,
}
use Kind::*;

pub const THUMBS: [&str; 5] = ["none", "round", "square", "bar", "pill"];
/// a section of settings: a heading over ruled rows, or rows inside a card
pub const SECTIONS: [&str; 2] = ["ruled", "card"];
/// the list of pages at the side of a window: a numbered tree, or a flat list with pictures
pub const NAVS: [&str; 2] = ["tree", "list"];
/// the page beside that list: a framed drawing sheet, or the bare window
pub const PAGES: [&str; 2] = ["sheet", "plain"];
/// the plates behind the pictures of pages; a page names one of these
pub const TINTS: [&str; 9] = ["blue", "green", "orange", "yellow", "red", "pink", "purple", "teal", "grey"];
/// what a surface is made of. `frosted` and `glass` need the window manager's effect; without it they are drawn dense
pub const MATTER: [&str; 4] = ["solid", "translucent", "frosted", "glass"];
pub const MATERIALS: [&str; 7] = ["panel", "menu", "popup", "card", "window", "tip", "notice"];
/// the setting that makes every material solid, whatever the rice says
pub const LESS_TRANSPARENCY: &str = "general.less_transparency";
/// how clear the materials are, 0 to 100: 50 is as the rice made them
pub const TRANSPARENCY: &str = "theme.transparency";
/// a corner as a share of the theme's radius; large ones end as a half circle
const SHARE: Kind = Num(0.0, 100.0);

/// (group, key, what it may be). Groups are `size`, `material.<name>` and `part.<name>`; only parts have states.
pub const KEYS: &[(&str, &str, Kind)] = &[
    ("size", "s1", Num(0.0, 40.0)),
    ("size", "s2", Num(0.0, 40.0)),
    ("size", "s3", Num(0.0, 60.0)),
    ("size", "s4", Num(0.0, 80.0)),
    ("size", "s5", Num(0.0, 120.0)),
    ("size", "row", Num(28.0, 96.0)),
    ("size", "item", Num(22.0, 72.0)),
    ("size", "control", Num(22.0, 64.0)),
    ("size", "head", Num(28.0, 96.0)),
    ("size", "r_tile", SHARE),
    ("size", "r_ctl", SHARE),
    ("size", "r_tag", SHARE),
    ("size", "r_toggle", SHARE),
    ("material.panel", "kind", One(&MATTER)),
    ("material.panel", "tint", Paint),
    ("material.panel", "opacity", Num(0.0, 1.0)),
    ("material.panel", "line", Paint),
    ("material.panel", "radius", SHARE),
    ("material.panel", "rim", Num(0.0, 1.0)),
    ("material.panel", "blur", Num(0.0, 1.0)),
    ("material.panel", "refraction", Num(0.0, 1.0)),
    ("material.panel", "edge", Num(0.0, 60.0)),
    ("material.panel", "dim", Num(0.0, 1.0)),
    ("material.panel", "saturation", Num(0.0, 2.0)),
    ("material.panel", "shadow", Num(0.0, 1.0)),
    ("material.panel", "spill", Num(0.0, 1.0)),
    ("material.panel", "depth", Num(0.0, 1.0)),
    ("material.panel", "flip", Num(0.0, 1.0)),
    ("material.panel", "glow", Num(0.0, 1.0)),
    ("material.menu", "kind", One(&MATTER)),
    ("material.menu", "tint", Paint),
    ("material.menu", "opacity", Num(0.0, 1.0)),
    ("material.menu", "line", Paint),
    ("material.menu", "radius", SHARE),
    ("material.menu", "rim", Num(0.0, 1.0)),
    ("material.menu", "blur", Num(0.0, 1.0)),
    ("material.menu", "refraction", Num(0.0, 1.0)),
    ("material.menu", "edge", Num(0.0, 60.0)),
    ("material.menu", "dim", Num(0.0, 1.0)),
    ("material.menu", "saturation", Num(0.0, 2.0)),
    ("material.menu", "shadow", Num(0.0, 1.0)),
    ("material.menu", "spill", Num(0.0, 1.0)),
    ("material.menu", "depth", Num(0.0, 1.0)),
    ("material.menu", "glow", Num(0.0, 1.0)),
    ("material.popup", "kind", One(&MATTER)),
    ("material.popup", "tint", Paint),
    ("material.popup", "opacity", Num(0.0, 1.0)),
    ("material.popup", "line", Paint),
    ("material.popup", "radius", SHARE),
    ("material.popup", "rim", Num(0.0, 1.0)),
    ("material.popup", "blur", Num(0.0, 1.0)),
    ("material.popup", "refraction", Num(0.0, 1.0)),
    ("material.popup", "edge", Num(0.0, 60.0)),
    ("material.popup", "dim", Num(0.0, 1.0)),
    ("material.popup", "saturation", Num(0.0, 2.0)),
    ("material.popup", "shadow", Num(0.0, 1.0)),
    ("material.popup", "spill", Num(0.0, 1.0)),
    ("material.popup", "depth", Num(0.0, 1.0)),
    ("material.popup", "glow", Num(0.0, 1.0)),
    ("material.card", "kind", One(&MATTER)),
    ("material.card", "tint", Paint),
    ("material.card", "opacity", Num(0.0, 1.0)),
    ("material.card", "line", Paint),
    ("material.card", "radius", SHARE),
    ("material.card", "rim", Num(0.0, 1.0)),
    ("material.card", "blur", Num(0.0, 1.0)),
    ("material.card", "refraction", Num(0.0, 1.0)),
    ("material.card", "edge", Num(0.0, 60.0)),
    ("material.card", "dim", Num(0.0, 1.0)),
    ("material.card", "saturation", Num(0.0, 2.0)),
    ("material.card", "shadow", Num(0.0, 1.0)),
    ("material.card", "spill", Num(0.0, 1.0)),
    ("material.card", "depth", Num(0.0, 1.0)),
    ("material.card", "glow", Num(0.0, 1.0)),
    ("material.window", "kind", One(&MATTER)),
    ("material.window", "tint", Paint),
    ("material.window", "opacity", Num(0.0, 1.0)),
    ("material.window", "line", Paint),
    ("material.window", "radius", SHARE),
    ("material.window", "rim", Num(0.0, 1.0)),
    ("material.window", "blur", Num(0.0, 1.0)),
    ("material.window", "refraction", Num(0.0, 1.0)),
    ("material.window", "edge", Num(0.0, 60.0)),
    ("material.window", "dim", Num(0.0, 1.0)),
    ("material.window", "saturation", Num(0.0, 2.0)),
    ("material.window", "shadow", Num(0.0, 1.0)),
    ("material.window", "spill", Num(0.0, 1.0)),
    ("material.window", "depth", Num(0.0, 1.0)),
    ("material.window", "glow", Num(0.0, 1.0)),
    ("material.tip", "kind", One(&MATTER)),
    ("material.tip", "tint", Paint),
    ("material.tip", "opacity", Num(0.0, 1.0)),
    ("material.tip", "line", Paint),
    ("material.tip", "radius", SHARE),
    ("material.tip", "rim", Num(0.0, 1.0)),
    ("material.tip", "blur", Num(0.0, 1.0)),
    ("material.tip", "refraction", Num(0.0, 1.0)),
    ("material.tip", "edge", Num(0.0, 60.0)),
    ("material.tip", "dim", Num(0.0, 1.0)),
    ("material.tip", "saturation", Num(0.0, 2.0)),
    ("material.tip", "shadow", Num(0.0, 1.0)),
    ("material.tip", "spill", Num(0.0, 1.0)),
    ("material.tip", "depth", Num(0.0, 1.0)),
    ("material.tip", "glow", Num(0.0, 1.0)),
    ("material.notice", "kind", One(&MATTER)),
    ("material.notice", "tint", Paint),
    ("material.notice", "opacity", Num(0.0, 1.0)),
    ("material.notice", "line", Paint),
    ("material.notice", "radius", SHARE),
    ("material.notice", "rim", Num(0.0, 1.0)),
    ("material.notice", "blur", Num(0.0, 1.0)),
    ("material.notice", "refraction", Num(0.0, 1.0)),
    ("material.notice", "edge", Num(0.0, 60.0)),
    ("material.notice", "dim", Num(0.0, 1.0)),
    ("material.notice", "saturation", Num(0.0, 2.0)),
    ("material.notice", "shadow", Num(0.0, 1.0)),
    ("material.notice", "spill", Num(0.0, 1.0)),
    ("material.notice", "depth", Num(0.0, 1.0)),
    ("material.notice", "glow", Num(0.0, 1.0)),
    ("part.button", "fill", Paint),
    ("part.button", "line", Paint),
    ("part.button", "text", Paint),
    ("part.button", "radius", SHARE),
    ("part.button", "opacity", Num(0.0, 1.0)),
    ("part.button", "mark", Paint),
    ("part.button", "mark_width", Num(0.0, 6.0)),
    ("part.button", "picture", Picture),
    ("part.button", "slice", Slice),
    ("part.button", "code", Code),
    ("part.quiet", "fill", Paint),
    ("part.quiet", "line", Paint),
    ("part.quiet", "text", Paint),
    ("part.toggle", "width", Num(24.0, 80.0)),
    ("part.toggle", "height", Num(12.0, 40.0)),
    ("part.toggle", "radius", SHARE),
    ("part.toggle", "fill", Paint),
    ("part.toggle", "line", Paint),
    ("part.toggle", "knob", Num(4.0, 36.0)),
    ("part.toggle", "knob_width", Num(0.0, 60.0)),
    ("part.toggle", "knob_radius", SHARE),
    ("part.toggle", "knob_color", Paint),
    ("part.toggle", "mark", Flag),
    ("part.toggle", "lens", Flag),
    ("part.toggle", "code", Code),
    ("part.check", "size", Num(10.0, 28.0)),
    ("part.check", "radius", SHARE),
    ("part.check", "fill", Paint),
    ("part.check", "line", Paint),
    ("part.check", "mark", Paint),
    ("part.tabs", "fill", Paint),
    ("part.tabs", "line", Paint),
    ("part.tabs", "radius", SHARE),
    ("part.tabs", "plate", Paint),
    ("part.tabs", "plate_line", Paint),
    ("part.tabs", "plate_width", Num(0.0, 6.0)),
    ("part.tabs", "plate_radius", SHARE),
    ("part.tabs", "lens", Flag),
    ("part.tabs", "text", Paint),
    ("part.field", "fill", Paint),
    ("part.field", "line", Paint),
    ("part.field", "radius", SHARE),
    ("part.field", "text", Paint),
    ("part.field", "hint", Paint),
    ("part.field", "picture", Picture),
    ("part.field", "slice", Slice),
    ("part.row", "fill", Paint),
    ("part.row", "radius", SHARE),
    ("part.row", "text", Paint),
    ("part.tile", "fill", Paint),
    ("part.tile", "line", Paint),
    ("part.tile", "text", Paint),
    ("part.tile", "line_width", Num(0.0, 6.0)),
    ("part.tile", "radius", SHARE),
    ("part.tile", "picture", Picture),
    ("part.tile", "slice", Slice),
    ("part.tag", "fill", Paint),
    ("part.tag", "line", Paint),
    ("part.tag", "radius", SHARE),
    ("part.tag", "text", Paint),
    ("part.tag", "picture", Picture),
    ("part.tag", "slice", Slice),
    ("part.folder", "back", Paint),
    ("part.folder", "front", Paint),
    ("part.folder", "line", Paint),
    ("part.folder", "sheet", Paint),
    ("part.folder", "radius", SHARE),
    ("part.section", "form", One(&SECTIONS)),
    ("part.section", "fill", Paint),
    ("part.section", "line", Paint),
    ("part.section", "radius", SHARE),
    ("part.section", "side", Num(0.0, 40.0)),
    ("part.section", "pad", Num(4.0, 32.0)),
    ("part.section", "gap", Num(8.0, 64.0)),
    ("part.section", "split", Num(0.0, 12.0)),
    ("part.nav", "form", One(&NAVS)),
    ("part.nav", "plate", Paint),
    ("part.nav", "plate_line", Paint),
    ("part.nav", "plate_radius", SHARE),
    ("part.nav", "fill", Paint),
    ("part.nav", "radius", SHARE),
    ("part.nav", "text", Paint),
    ("part.page", "form", One(&PAGES)),
    ("part.tint", "blue", Paint),
    ("part.tint", "green", Paint),
    ("part.tint", "orange", Paint),
    ("part.tint", "yellow", Paint),
    ("part.tint", "red", Paint),
    ("part.tint", "pink", Paint),
    ("part.tint", "purple", Paint),
    ("part.tint", "teal", Paint),
    ("part.tint", "grey", Paint),
    ("part.tint", "text", Paint),
    ("part.tint", "radius", SHARE),
    ("part.scroll", "track", Num(1.0, 16.0)),
    ("part.scroll", "fill", Paint),
    ("part.scroll", "round", Flag),
    ("part.scroll", "fade", Num(0.0, 64.0)),
    ("part.shade", "fill", Paint),
    ("part.slider", "track", Num(1.0, 20.0)),
    ("part.slider", "ticks", Flag),
    ("part.slider", "big", Num(0.0, 64.0)),
    ("part.slider", "gap", Num(3.0, 40.0)),
    ("part.slider", "round", Flag),
    ("part.slider", "fill", Paint),
    ("part.slider", "line", Paint),
    ("part.slider", "thumb", One(&THUMBS)),
    ("part.slider", "thumb_size", Num(4.0, 48.0)),
    ("part.slider", "thumb_width", Num(1.0, 48.0)),
    ("part.slider", "thumb_color", Paint),
    ("part.slider", "split", Num(0.0, 12.0)),
    ("part.slider", "lens", Flag),
    ("part.slider", "code", Code),
    ("part.progress", "track", Num(1.0, 20.0)),
    ("part.progress", "round", Flag),
    ("part.progress", "fill", Paint),
    ("part.progress", "line", Paint),
    ("part.progress", "split", Num(0.0, 12.0)),
    ("part.progress", "code", Code),
    ("part.label", "caps", Flag),
    ("part.label", "track", Num(0.0, 4.0)),
    ("part.label", "rule", Flag),
    ("part.press", "swell", Num(-1.0, 1.5)),
    ("part.wave", "strength", Num(0.0, 0.5)),
    ("part.wave", "ms", Num(50.0, 1000.0)),
];

/// dotted key → value, as written: `part.slider.track`, `part.slider.hover.thumb_size`
pub type Layer = BTreeMap<String, Json>;

/// `part.slider.hover.track` → (`part.slider`, Some(`hover`), `track`)
fn split(key: &str) -> Option<(&str, Option<&str>, &str)> {
    let (head, name) = key.rsplit_once('.')?;
    match head.rsplit_once('.') {
        Some((group, state)) if group.starts_with("part.") && STATES.contains(&state) => Some((group, Some(state), name)),
        _ => Some((head, None, name)),
    }
}

pub fn kind_of(key: &str) -> Option<Kind> {
    let (group, state, name) = split(key)?;
    KEYS.iter().find(|k| k.0 == group && k.1 == name).map(|k| k.2).filter(|k| state.is_none() || *k != Code)
}

/// the states a key may be written with
fn states(group: &str, kind: Kind) -> &'static [&'static str] {
    if group.starts_with("part.") && kind != Code { &STATES } else { &[] }
}

/// `name` or `name@per cent` → the name and the opacity 0 … 1
fn paint_name(s: &str) -> Option<(&str, f64)> {
    let (name, share) = match s.split_once('@') {
        Some((n, p)) => (n, p.parse::<f64>().ok().filter(|p| (0.0..=100.0).contains(p))? / 100.0),
        None => (s, 1.0),
    };
    (!name.is_empty()).then_some((name, share))
}

/// why `v` cannot be the value of a key, None if it can
fn wrong(kind: Kind, v: &Json) -> Option<String> {
    match kind {
        Num(min, max) => match v.as_f64() {
            Some(n) if (min..=max).contains(&n) => None,
            Some(n) => Some(format!("{n} is not between {min} and {max}")),
            None => Some("must be a number".into()),
        },
        Flag => (!v.is_boolean()).then(|| "must be true or false".into()),
        One(names) => (!v.as_str().is_some_and(|s| names.contains(&s))).then(|| format!("must be one of: {}", names.join(", "))),
        Paint => {
            let s = v.as_str().unwrap_or("");
            let named = || paint_name(s).is_some_and(|(n, _)| crate::theme::is_token(n));
            (s != "none" && !crate::theme::is_hex(s) && !named()).then(|| "must be a colour of the theme, #rrggbb or \"none\"".into())
        }
        Picture | Code => match v.as_str() {
            Some("") => None,
            Some(s) => crate::parts::relative(s, if kind == Code { "qml" } else { "svg" }).err(),
            None => Some("must be the name of a file".into()),
        },
        Slice => {
            let side = |v: &Json| v.as_f64().is_some_and(|n| (0.0..=crate::parts::MAX_SIDE).contains(&n));
            let good = side(v) || v.as_array().is_some_and(|a| a.len() == 4 && a.iter().all(side));
            (!good).then(|| format!("must be a number up to {}, or four of them: left, top, right, bottom", crate::parts::MAX_SIDE))
        }
    }
}

/// what one file says, and what is wrong with it: (values that can be used, wrong values, unknown keys)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub values: Layer,
    /// a value that cannot be used; the one of the style below applies
    pub problems: Vec<String>,
    /// a key this version does not know, perhaps from a newer one
    pub unknown: Vec<String>,
}

pub fn read(text: &str) -> Read {
    let mut out = Read::default();
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            out.problems.push(e.to_string());
            return out;
        }
    };
    let mut flat = Layer::new();
    crate::theme::flatten("", &table, &mut flat);
    for (k, v) in flat {
        match kind_of(&k) {
            None => out.unknown.push(k),
            Some(kind) => match wrong(kind, &v) {
                Some(why) => out.problems.push(format!("\"{k}\": {why}")),
                None => {
                    out.values.insert(k, v);
                }
            },
        }
    }
    out
}

/// Lay `top` over `low`. Who says how a part looks at rest says it for its states too: otherwise a thumb made larger would
/// shrink under the pointer to the size the style below had for that. The colours of what is switched on stay: they are
/// a set of their own (the main button of a question is one), and half of it would be words nobody can read.
pub fn over(low: &mut Layer, top: &Layer) {
    for k in top.keys() {
        if let Some((group, None, name)) = split(k) {
            if group.starts_with("part.") {
                let paint = matches!(kind_of(k), Some(Paint));
                for s in STATES.iter().filter(|s| !(paint && **s == "on")) {
                    low.remove(&format!("{group}.{s}.{name}"));
                }
            }
        }
    }
    low.extend(top.iter().map(|(k, v)| (k.clone(), v.clone())));
}

/// every key a layer may have, the states of the parts included
pub fn keys() -> impl Iterator<Item = String> {
    KEYS.iter().flat_map(|(group, key, kind)| {
        std::iter::once(format!("{group}.{key}")).chain(states(group, *kind).iter().map(move |s| format!("{group}.{s}.{key}")))
    })
}

pub fn built_in() -> Layer {
    read(BUILT_IN).values
}

/// Every material that lets something through, from almost dense (-1) over what the rice says (0) to clear (1). Up to 0 text
/// is at least as readable as the rice made it; past it that is the user's own choice.
fn clearer(values: &mut Layer, by: f64) {
    for m in MATERIALS {
        let effect = match values.get(&format!("material.{m}.kind")).and_then(Json::as_str) {
            Some("glass" | "frosted") => true,
            Some("translucent") => false,
            _ => continue,
        };
        let mut change = |name: &str, f: &dyn Fn(f64) -> f64| {
            if let Some(v) = values.get_mut(&format!("material.{m}.{name}")) {
                *v = json!((f(v.as_f64().unwrap_or(0.0)) * 1000.0).round() / 1000.0);
            }
        };
        if by < 0.0 {
            change("opacity", &|v| v + (v.max(0.96) - v) * -by);
        } else if effect {
            change("opacity", &|v| v * (1.0 - by));
            change("dim", &|v| v * (1.0 - 0.75 * by));
            change("blur", &|v| v * (1.0 - 0.7 * by));
        } else {
            change("opacity", &|v| v * (1.0 - 0.5 * by));
        }
    }
}

const LIQUID: &str = include_str!("../../../rices/liquid-glass/style.toml");

/// `material.menu` of Liquid Glass at this `theme.transparency`. A window in hand is glass in every look: in one whose own
/// menus are not, it is made of this.
pub fn liquid_menu(clear: Option<&Json>) -> Json {
    let own = |k: &str| clear.filter(|_| k == TRANSPARENCY).cloned();
    Style::new(&[&read(LIQUID).values], &own, &crate::theme::standard()).to_json()["material"]["menu"].take()
}

/// the style in use, with the colours of the theme in use
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style {
    /// every key, those of the states too; colours as `#rrggbbaa`
    values: Layer,
}

impl Style {
    /// `own`: a value the user gave to `style.<key>`
    pub fn new(layers: &[&Layer], own: &dyn Fn(&str) -> Option<Json>, theme: &Resolved) -> Style {
        let mut all = built_in();
        for l in layers {
            over(&mut all, l);
        }
        let mut mine = Layer::new();
        // files are a rice's to name: it has checked them
        for (group, name, kind) in KEYS.iter().filter(|k| !matches!(k.2, Picture | Code)) {
            let states = states(group, *kind).iter().map(|s| format!("{group}.{s}.{name}"));
            for k in std::iter::once(format!("{group}.{name}")).chain(states) {
                if let Some(v) = own(&format!("style.{k}")).filter(|v| wrong(*kind, v).is_none()) {
                    mine.insert(k, v);
                }
            }
        }
        over(&mut all, &mine);
        let mut values = Layer::new();
        for (group, name, kind) in KEYS {
            let at_rest = all.get(&format!("{group}.{name}")).cloned().unwrap_or(Json::Null);
            let ready = |v: &Json| if *kind == Paint { json!(paint(v.as_str().unwrap_or("none"), theme)) } else { v.clone() };
            {
                for s in states(group, *kind) {
                    let k = format!("{group}.{s}.{name}");
                    values.insert(k.clone(), ready(all.get(&k).unwrap_or(&at_rest)));
                }
            }
            values.insert(format!("{group}.{name}"), ready(&at_rest));
        }
        if let Some(clear) = own(TRANSPARENCY).and_then(|v| v.as_f64()) {
            clearer(&mut values, (clear.clamp(0.0, 100.0) - 50.0) / 50.0);
        }
        if own(LESS_TRANSPARENCY).and_then(|v| v.as_bool()) == Some(true) {
            for m in MATERIALS {
                values.insert(format!("material.{m}.kind"), json!("solid"));
                values.insert(format!("material.{m}.opacity"), json!(1.0));
                // the tint may be clear by itself ("paper@60")
                if let Some(Json::String(tint)) = values.get_mut(&format!("material.{m}.tint")) {
                    tint.replace_range(7.., "ff");
                }
            }
        }
        Style { values }
    }

    /// Put the colours of each state into its picture and keep the result in `dir`; the value becomes that file. A picture
    /// that cannot be drawn is none, and why is returned.
    pub fn draw_pictures(&mut self, theme: &Resolved, dir: &std::path::Path) -> Vec<String> {
        let mut problems = vec![];
        let keys: Vec<String> = self.values.keys().filter(|k| kind_of(k) == Some(Picture)).cloned().collect();
        for key in keys {
            let source = self.text(&key).to_string();
            if source.is_empty() {
                continue;
            }
            let base = key.strip_suffix(".picture").unwrap_or(&key);
            let colour = |name: &str| {
                let own = self.values.get(&format!("{base}.{name}")).and_then(Json::as_str);
                let c = own.map_or_else(|| paint(if name == "text" { "ink" } else { name }, theme), str::to_string);
                // Qt reads eight digits as alpha first
                if c.ends_with("ff") { c[..7].to_string() } else { format!("#{}{}", &c[7..9], &c[1..7]) }
            };
            let drawn = crate::parts::read_svg(std::path::Path::new(&source))
                .and_then(|svg| {
                    let s = self.values.get(&format!("{base}.slice"));
                    let side = |i: usize| s.and_then(|s| s.as_f64().or_else(|| s.get(i)?.as_f64())).unwrap_or(0.0);
                    if side(0) + side(2) > svg.width || side(1) + side(3) > svg.height {
                        return Err("the slices are larger than the picture".into());
                    }
                    crate::parts::keep(dir, &crate::parts::recolour(&svg.body, &colour)).map_err(|e| e.to_string())
                });
            let file = match drawn {
                Ok(f) => f.to_string_lossy().into_owned(),
                Err(why) => {
                    problems.push(format!("\"{key}\": {source}: {why}"));
                    String::new()
                }
            };
            self.values.insert(key, json!(file));
        }
        problems
    }

    /// `part.slider.track`, `part.slider.hover.track`
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.values.get(key)
    }
    pub fn num(&self, key: &str) -> f64 {
        self.get(key).and_then(Json::as_f64).unwrap_or(0.0)
    }
    pub fn flag(&self, key: &str) -> bool {
        self.get(key).and_then(Json::as_bool).unwrap_or(false)
    }
    /// a choice, or a colour as `#rrggbbaa`
    pub fn text(&self, key: &str) -> &str {
        self.get(key).and_then(Json::as_str).unwrap_or("")
    }

    /// For programs that are not ours, as one word: `slider.track=8:slider.hover.track=8:…`, the names of [`Style::to_json`]
    /// and colours as `#rrggbbaa`. `scripts/kvarts-look` hands it to Qt and GTK.
    pub fn to_line(&self) -> String {
        // files are for the shell alone
        let numbers = self.values.iter().filter(|(k, _)| !matches!(kind_of(k), Some(Picture | Slice | Code)));
        numbers.map(|(k, v)| format!("{}={}", k.strip_prefix("part.").unwrap_or(k), v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect::<Vec<_>>().join(":")
    }

    /// For QML: `{ size: {…}, material: { menu: {…} }, slider: { track: 8, hover: { track: 8 } } }`, colours as Qt writes them
    /// (`#aarrggbb`)
    pub fn to_json(&self) -> Json {
        let mut out = Map::new();
        for (k, v) in &self.values {
            let v = match (kind_of(k), v.as_str()) {
                (Some(Paint), Some(s)) => json!(format!("#{}{}", &s[7..9], &s[1..7])),
                _ => v.clone(),
            };
            let mut at = &mut out;
            let mut path: Vec<&str> = k.strip_prefix("part.").unwrap_or(k).split('.').collect();
            let name = path.pop().unwrap_or_default();
            for p in path {
                at = at.entry(p).or_insert_with(|| json!({})).as_object_mut().expect("a group is never a value");
            }
            at.insert(name.into(), v);
        }
        Json::Object(out)
    }
}

/// a colour as written → `#rrggbbaa`
fn paint(s: &str, theme: &Resolved) -> String {
    if s == "none" {
        return "#00000000".into();
    }
    let (hex, share) = if s.starts_with('#') { (s, 1.0) } else { paint_name(s).map(|(n, a)| (theme.color(n), a)).unwrap_or(("#ff00ff", 1.0)) };
    let h = hex.trim_start_matches('#').to_lowercase();
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h };
    let alpha = h.get(6..8).and_then(|a| u8::from_str_radix(a, 16).ok()).unwrap_or(255);
    format!("#{}{:02x}", h.get(..6).unwrap_or("ff00ff"), (f64::from(alpha) * share).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(rice: &str, own: &[(&str, Json)]) -> Style {
        let r = read(rice);
        assert!(r.problems.is_empty() && r.unknown.is_empty(), "{r:?}");
        Style::new(&[&r.values], &|k| own.iter().find(|o| o.0 == k).map(|o| o.1.clone()), &crate::theme::standard())
    }

    /// The answer of glass to a press belongs to a rice that asks for it: the standard buttons shrink and nothing glows.
    #[test]
    fn a_press_lights_and_swells_only_where_a_rice_asks() {
        let of = |s: &Style| {
            let j = s.to_json();
            (j["press"]["swell"].as_f64().unwrap(), j["material"]["panel"]["glow"].as_f64().unwrap())
        };
        assert_eq!(of(&style("", &[])), (-1.0, 0.0));
        let (swell, glow) = of(&style(include_str!("../../../rices/liquid-glass/style.toml"), &[]));
        assert!(swell > 0.0 && glow > 0.0, "swell {swell}, glow {glow}");
    }

    #[test]
    fn the_standard_style_gives_every_key_a_value() {
        let r = read(BUILT_IN);
        assert!(r.problems.is_empty() && r.unknown.is_empty(), "{r:?}");
        for (group, name, _) in KEYS {
            assert!(r.values.contains_key(&format!("{group}.{name}")), "{group}.{name} has no value in rices/kvarts/style.toml");
        }
    }

    /// The shell has the standard style as a file for the moments when kvarts-configd does not answer.
    /// `KVARTS_BLESS=1 cargo test -p kvarts-config standard_style` writes it anew.
    #[test]
    fn the_shell_has_the_same_standard_style() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shell/qml/Kvarts/style.js");
        let json = serde_json::to_string_pretty(&style("", &[]).to_json()).unwrap();
        let text = format!(".pragma library\n// Made from rices/kvarts/style.toml: KVARTS_BLESS=1 cargo test -p kvarts-config standard_style\nvar data = {json}\n");
        if std::env::var_os("KVARTS_BLESS").is_some() {
            std::fs::write(&file, &text).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap_or_default(), text, "style.js is out of step with style.toml");
    }

    /// The lists at the end of the guide for authors of rices are made from what the code takes.
    /// `KVARTS_BLESS=1 cargo test -p kvarts-config rice_guide` writes them anew.
    #[test]
    fn the_rice_guide_lists_every_key() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/RICE-GUIDE.md");
        let (start, end) = ("cargo test -p kvarts-config rice_guide -->\n", "<!-- end -->");
        let takes = |k: &Kind| match k {
            Num(a, b) => format!("a number from {a} to {b}"),
            Flag => "`true` or `false`".into(),
            Paint => "a colour".into(),
            Picture => "the name of an `.svg` file of the rice, or `\"\"`".into(),
            Slice => "a number of pixels, or four: left, top, right, bottom".into(),
            Code => "the name of a `.qml` file of the rice, or `\"\"`; not per state".into(),
            One(all) => format!("`{}`", all.join("`, `")),
        };
        // groups with the same keys are one table
        let mut tables: Vec<(Vec<&str>, String)> = vec![];
        let mut groups: Vec<&str> = KEYS.iter().map(|k| k.0).collect();
        groups.dedup();
        for g in groups {
            let rows: String = KEYS.iter().filter(|k| k.0 == g).map(|(_, key, kind)| format!("| `{key}` | {} |\n", takes(kind))).collect();
            match tables.iter_mut().find(|t| t.1 == rows) {
                Some(t) => t.0.push(g),
                None => tables.push((vec![g], rows)),
            }
        }
        let code = |v: &[&str]| format!("`{}`", v.join("`, `"));
        let colours: Vec<String> = crate::theme::standard().colors.keys().cloned().collect();
        let mut lists = format!("\n### Colours of the theme\n\n`{}`\n", colours.join("`, `"));
        lists += &format!(
            "\n### What a rice may not set\n\nNo setting whose key starts with {}; except {}.\n",
            code(crate::rice::SYSTEM_KEYS),
            code(crate::rice::LOOK_KEYS)
        );
        lists += &format!("\n### Keys of style.toml\n\nThe tables of parts (`part.*`) may also be written with a state: {}.\n", code(&STATES));
        for (groups, rows) in tables {
            lists += &format!("\n#### {}\n\n| Key | Takes |\n|---|---|\n{rows}", groups.iter().map(|g| format!("`[{g}]`")).collect::<Vec<_>>().join(", "));
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let (head, tail) = text.split_once(start).unwrap();
        let (old, tail) = tail.split_once(end).unwrap();
        if std::env::var_os("KVARTS_BLESS").is_some() {
            std::fs::write(&file, format!("{head}{start}{lists}{end}{tail}")).unwrap();
        } else {
            assert_eq!(old, lists, "docs/RICE-GUIDE.md is out of step with the code");
        }
    }

    #[test]
    fn a_wrong_value_and_an_unknown_key_are_said_and_left_out() {
        let r = read("[part.slider]\ntrack = 900\nfill = \"no-such\"\nthumb = \"heart\"\nticks = 1\nwings = 2\nline = \"ink@40\"\n[part.slider.hover]\ntrack = 3\n[part.nothing]\nx = 1");
        assert_eq!(r.problems.len(), 4, "{:?}", r.problems);
        assert_eq!(r.unknown, ["part.nothing.x", "part.slider.wings"]);
        assert_eq!(r.values.keys().collect::<Vec<_>>(), ["part.slider.hover.track", "part.slider.line"]);
        assert_eq!(read("[part").problems.len(), 1);
    }

    #[test]
    fn the_main_button_keeps_its_colours_when_only_the_plain_one_changes() {
        let mut low = built_in();
        let (fill, press) = (low.get("part.button.on.fill").cloned(), low.contains_key("part.button.press.fill"));
        assert!(fill.is_some() && press);
        over(&mut low, &read("[part.button]\nfill = \"ink-bright@12\"\n").values);
        assert_eq!(low.get("part.button.on.fill").cloned(), fill);
        assert!(!low.contains_key("part.button.press.fill"));
    }

    #[test]
    fn a_state_is_as_at_rest_unless_it_says_otherwise() {
        let s = style("", &[]);
        assert_eq!((s.num("part.slider.thumb_size"), s.num("part.slider.hover.thumb_size"), s.num("part.slider.press.thumb_size")), (14.0, 18.0, 14.0));
        // a rice that says it for the part at rest says it for the states
        let s = style("[part.slider]\nthumb_size = 22", &[]);
        assert_eq!((s.num("part.slider.hover.thumb_size"), s.num("part.slider.track")), (22.0, 8.0));
        let s = style("[part.slider]\nthumb_size = 22\n[part.slider.hover]\nthumb_size = 24", &[]);
        assert_eq!(s.num("part.slider.hover.thumb_size"), 24.0);
    }

    #[test]
    fn the_user_makes_glass_clearer_or_denser() {
        let glass = "[material.menu]\nkind = \"glass\"\nopacity = 0.2\ndim = 0.6\nblur = 0.4\n[material.tip]\nkind = \"translucent\"\nopacity = 0.8\n";
        let at = |v: i32| style(glass, &[(TRANSPARENCY, json!(v))]);
        assert_eq!(at(50), style(glass, &[]), "the middle is the rice's own");
        let of = |v: i32, k: &str| at(v).num(&format!("material.{k}"));
        assert_eq!((of(100, "menu.opacity"), of(100, "menu.dim"), of(100, "menu.blur")), (0.0, 0.15, 0.12));
        assert_eq!((of(0, "menu.opacity"), of(0, "menu.dim"), of(0, "tip.opacity")), (0.96, 0.6, 0.96));
        assert_eq!(of(100, "tip.opacity"), 0.4);
        assert!(of(25, "menu.opacity") > of(50, "menu.opacity") && of(75, "menu.dim") < of(50, "menu.dim"));
        assert_eq!(of(100, "panel.opacity"), 1.0, "what is solid stays so");
        let solid = style(glass, &[(TRANSPARENCY, json!(100)), (LESS_TRANSPARENCY, json!(true))]);
        assert_eq!(solid.num("material.menu.opacity"), 1.0);
    }

    #[test]
    fn less_transparency_makes_every_material_solid() {
        let glass = "[material.menu]\nkind = \"glass\"\ntint = \"ink@30\"\nopacity = 0.4";
        let s = style(glass, &[]);
        assert_eq!((s.text("material.menu.kind"), s.num("material.menu.opacity")), ("glass", 0.4));
        let s = style(glass, &[(LESS_TRANSPARENCY, json!(true))]);
        assert_eq!((s.text("material.menu.kind"), s.num("material.menu.opacity")), ("solid", 1.0));
        assert!(s.text("material.menu.tint").ends_with("ff"));
        assert_eq!(s.text("material.card.kind"), "solid");
    }

    #[test]
    fn what_the_user_set_lies_above_the_rice() {
        let own = [("style.part.slider.track", json!(3)), ("style.part.slider.gap", json!("wide"))];
        let s = style("[part.slider]\ntrack = 6\ngap = 9", &own);
        assert_eq!((s.num("part.slider.track"), s.num("part.slider.gap")), (3.0, 9.0));
    }

    #[test]
    fn lists_melt_at_their_edges_only_where_a_rice_asks() {
        let glass = read(include_str!("../../../rices/liquid-glass/style.toml"));
        assert!(Style::new(&[&glass.values], &|_| None, &crate::theme::standard()).num("part.scroll.fade") > 0.0);
        assert_eq!(style("", &[]).num("part.scroll.fade"), 0.0);
    }

    #[test]
    fn colours_come_from_the_theme() {
        let s = style("[part.slider]\nfill = \"red@50\"\nline = \"none\"\nthumb_color = \"#abc\"", &[]);
        assert_eq!((s.text("part.slider.fill"), s.text("part.slider.line"), s.text("part.slider.thumb_color")), ("#e2342a80", "#00000000", "#aabbccff"));
        let j = s.to_json();
        assert_eq!((&j["slider"]["fill"], &j["slider"]["hover"]["thumb"], &j["slider"]["track"]), (&json!("#80e2342a"), &json!("bar"), &json!(8)));
    }

    /// What draws a part and does not take a value says so here, with the reason.
    const NOT_FOR: &[(&str, &str)] = &[
        ("kit.slint", "progress."), // no Slint window has a progress bar
        ("kit.slint", "check."),    // …nor a box to tick: they have switches
        ("kit.slint", "button.mark"), // a chosen button is a tab or a tile there
        ("kit.slint", "folder."), // folders are drawn by the file manager of the shell
        ("kvarts-style.cpp", "folder."),
        ("parts.css", "folder."),
        ("kvarts-style.cpp", "tabs.lens"), // other programs cannot bend what lies under a part
        ("kvarts-style.cpp", "slider.lens"),
        ("parts.css", "tabs.lens"),
        ("parts.css", "slider.lens"),
        ("parts.css", "slider.gap"), // GTK does not know the steps of a slider, so it draws no ticks
        ("parts.css", "toggle.lens"),
        ("parts.css", "toggle.mark"), // GTK draws neither the mark, nor a gap in a bar, nor a wave
        ("parts.css", "progress.split"),
        ("parts.css", "wave."),
        ("parts.css", "label."), // the programs of others write their labels themselves
        ("kvarts-style.cpp", "label."),
        ("kit.slint", "slider.big"), // the main level of a menu of the panel
        ("parts.css", "slider.big"),
        ("kvarts-style.cpp", "slider.big"),
        ("kit.slint", "label.rule"),
        ("kvarts-style.cpp", "wave."),
        ("kvarts-style.cpp", "toggle."), // Qt has no switch
        ("kvarts-style.cpp", "field.text"), // Qt writes the text itself, in the colours of the scheme
        ("kvarts-style.cpp", "field.hint"),
        ("kvarts-style.cpp", "tabs.fill"), // its tabs stand on the window, without a frame
        ("kvarts-style.cpp", "tabs.line"),
        ("kvarts-style.cpp", "tabs.radius"),
        ("kvarts-style.cpp", "tile."), // tiles, tags and the shade are the shell's own parts
        ("kvarts-style.cpp", "tag."),
        ("kvarts-style.cpp", "shade."),
        // windows with a list of pages and groups of settings are drawn by the kit; the shell and other programs have none
        ("Kvarts.Controls", "section."),
        ("Kvarts.Controls", "nav."),
        ("Kvarts.Controls", "page."),
        ("Kvarts.Controls", "tint."),
        ("kvarts-style.cpp", "section."),
        ("kvarts-style.cpp", "nav."),
        ("kvarts-style.cpp", "page."),
        ("kvarts-style.cpp", "tint."),
        ("parts.css", "section."),
        ("parts.css", "nav."),
        ("parts.css", "page."),
        ("parts.css", "tint."),
        ("parts.css", "tile."),
        ("parts.css", "tag."),
        ("parts.css", "shade."),
        // a button of another program or of Settings keeps its size under the pointer
        ("kit.slint", "press."),
        ("kvarts-style.cpp", "press."),
        ("parts.css", "press."),
        // lists are faded by the shell alone: the others draw their scroll areas without an effect over them
        ("kit.slint", "scroll.fade"),
        ("kvarts-style.cpp", "scroll.fade"),
        ("parts.css", "scroll.fade"),
    ];

    #[test]
    fn everything_that_draws_takes_every_value() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let file = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let dir = |d: &str| std::fs::read_dir(root.join(d)).unwrap().flatten().map(|f| std::fs::read_to_string(f.path()).unwrap_or_default()).collect::<Vec<_>>();
        let controls = dir("shell/qml/Kvarts/Controls");
        let receivers = [
            ("Kvarts.Controls", controls.concat(), "Style."),
            ("kit.slint", file("crates/kvarts-ui/src/lib.rs"), "\"part."),
            ("kvarts-style.cpp", file("qt/style/kvarts-style.cpp"), "\"part."),
            ("parts.css", file("gtk/parts.css"), ""),
        ];
        let mut bad = vec![];
        for (group, key, kind) in KEYS.iter().filter(|k| k.0.starts_with("part.")) {
            let name = format!("{}.{key}", &group[5..]);
            for (who, text, before) in &receivers {
                // pictures and code of a rice are drawn by the shell only
                if matches!(kind, Picture | Slice | Code) && *who != "Kvarts.Controls" {
                    continue;
                }
                let before = if *who == "kvarts-style.cpp" { "\"" } else { before };
                let has = |text: &str, at: &str| text.match_indices(at).any(|(i, _)| !text[i + at.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
                let mut used = has(text, &format!("{before}{name}"));
                used |= STATES.iter().any(|s| has(text, &format!("{before}{}.{s}.{key}", &group[5..])));
                // a control picks the state first and the value after it: `Style.button` … `.fill`
                used |= *who == "Kvarts.Controls" && controls.iter().any(|t| has(t, &format!("Style.{}", &group[5..])) && has(t, &format!(".{key}")));
                // pictures: the control hands the look of the part to the one place that draws them
                if matches!(kind, Picture | Slice) {
                    used = controls.iter().any(|t| has(t, &format!("Style.{}", &group[5..])) && (t.contains("skin: ") || t.contains("Skin {")));
                }
                if !used && !NOT_FOR.iter().any(|(w, n)| w == who && name.starts_with(n)) {
                    bad.push(format!("{who} does not take {name}"));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn one_style_gives_all_of_them_the_same_numbers() {
        let s = style("[part.slider]\ntrack = 5\nticks = false\nround = true\nthumb = \"round\"\nthumb_size = 21\nfill = \"#12345680\"\n", &[]);
        assert_eq!((&s.to_json()["slider"]["track"], &s.to_json()["slider"]["fill"]), (&json!(5), &json!("#80123456")));
        let line = s.to_line();
        assert!(line.split(':').any(|p| p == "slider.track=5") && line.split(':').any(|p| p == "slider.fill=#12345680"), "{line}");
        assert!(line.chars().all(|c| c.is_ascii_alphanumeric() || "=:.#_-".contains(c)), "one word for a shell and for an ini file: {line}");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let css = std::process::Command::new("sh").arg(root.join("scripts/kvarts-look")).args(["parts", &line])
            .stdin(std::fs::File::open(root.join("gtk/parts.css")).unwrap()).output().unwrap();
        let (css, err) = (String::from_utf8(css.stdout).unwrap(), String::from_utf8(css.stderr).unwrap());
        assert!(err.is_empty() && !css.contains('$') && !css.contains("/*if"), "{err}{css}");
        for want in ["trough { min-height: 5px; }", "min-width: 21px; margin: -8px 0", "rgba(18,52,86,0.502)", "border-radius: 99px"] {
            assert!(css.contains(want), "no {want} in {css}");
        }
    }
}
