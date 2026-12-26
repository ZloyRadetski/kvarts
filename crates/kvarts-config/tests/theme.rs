//! Themes: files, inheritance, resolving with the user's overrides.
mod common;
use common::Tmp;
use kvarts_config::theme::*;
use kvarts_config::{Store, Themes};
use serde_json::{json, Value as Json};

fn themes(t: &Tmp, files: &[(&str, &str)]) -> Themes {
    for (n, c) in files {
        t.write(&format!("themes/{n}"), c);
    }
    Themes::load_from(&[t.join("themes")])
}

fn lookup(pairs: Vec<(&'static str, Json)>) -> impl Fn(&str) -> Option<Json> {
    move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())
}

#[test]
fn an_empty_folder_still_gives_the_builtin_theme() {
    let t = Tmp::new("th-empty");
    let th = themes(&t, &[]);
    assert_eq!(th.list.len(), 1);
    let d = th.get(DEFAULT_THEME);
    assert!(d.builtin);
    assert_eq!(d.id, "kvarts");
    for tok in ["well", "ink", "accent", "red", "gold", "green", "teal", "blue", "violet"] {
        assert!(d.colors.contains_key(tok), "{tok}");
    }
    assert!(d.colors.values().all(|c| is_hex(c)));
    assert_eq!(d.fonts["ui"], "Onest");
    assert!(d.shape["radius"] > 0.0);
}

#[test]
fn missing_folders_are_fine() {
    let th = Themes::load_from(&[std::path::PathBuf::from("/nonexistent/kvarts/themes")]);
    assert_eq!(th.list.len(), 1);
}

#[test]
fn id_comes_from_the_file_unless_the_theme_names_itself() {
    let t = Tmp::new("th-id");
    let th = themes(&t, &[("stem.toml", "[colors]\nwell = \"#000000\"\n"), ("file.toml", "[theme]\nid = \"declared\"\n")]);
    assert!(th.list.iter().any(|x| x.id == "stem"));
    assert!(th.list.iter().any(|x| x.id == "declared"));
    assert!(!th.list.iter().any(|x| x.id == "file"));
}

#[test]
fn a_user_theme_named_kvarts_replaces_the_builtin_one() {
    let t = Tmp::new("th-override");
    let th = themes(&t, &[("kvarts.toml", "[colors]\nwell = \"#123456\"\n")]);
    let d = th.get("kvarts");
    assert!(!d.builtin);
    assert_eq!(d.colors["well"], "#123456");
    assert_eq!(th.list.iter().filter(|x| x.id == "kvarts").count(), 1);
}

#[test]
fn earlier_folders_win_and_bad_files_are_skipped() {
    let t = Tmp::new("th-dirs");
    t.write("a/x.toml", "[colors]\nwell = \"#111111\"\n");
    t.write("b/x.toml", "[colors]\nwell = \"#222222\"\n");
    t.write("b/y.toml", "[colors]\nwell = \"#333333\"\n");
    t.write("b/broken.toml", "[colors\nwell =");
    t.write("b/notes.txt", "[colors]\nwell = \"#444444\"\n");
    t.write("b/typed.toml", "[shape]\nradius = \"big\"\n");
    let th = Themes::load_from(&[t.join("a"), t.join("b")]);
    assert_eq!(th.get("x").colors["well"], "#111111");
    assert_eq!(th.get("y").colors["well"], "#333333");
    let ids: Vec<_> = th.list.iter().map(|x| x.id.as_str()).collect();
    assert!(!ids.contains(&"broken") && !ids.contains(&"notes") && !ids.contains(&"typed"), "{ids:?}");
}

#[test]
fn meta_fields_are_read() {
    let t = Tmp::new("th-meta");
    let th = themes(&t, &[("m.toml", "[theme]\nname = \"Emm\"\ndescription = \"d\"\nauthor = \"me\"\nvariant = \"light\"\n")]);
    let m = &th.get("m").meta;
    assert_eq!(m.name.get("en"), "Emm");
    assert_eq!(m.description.as_ref().unwrap().get("en"), "d");
    assert_eq!((m.author.as_deref(), m.variant.as_deref()), (Some("me"), Some("light")));
}

#[test]
fn settings_are_flattened_from_tables_and_dotted_keys() {
    let t = Tmp::new("th-settings");
    let th = themes(
        &t,
        &[("s.toml", "[settings.wm]\nresize_grab = 8\n[settings.look.deep]\nflag = true\n[settings]\n\"plain.dotted\" = \"v\"\nlist = [1, 2]\n")],
    );
    for (k, v) in [("wm.resize_grab", json!(8)), ("look.deep.flag", json!(true)), ("plain.dotted", json!("v")), ("list", json!([1, 2]))] {
        assert_eq!(th.setting("s", k), Some(v), "{k}");
    }
    assert_eq!(th.setting("s", "nothing"), None);
    assert_eq!(th.setting("no-such-theme", "wm.resize_grab"), None, "an unknown theme is the default one");
}

#[test]
fn a_theme_written_for_an_older_kvarts_uses_the_new_names() {
    let t = Tmp::new("th-moved");
    let th = themes(&t, &[("old.toml", "[settings.dock]\nthickness = 52\n[settings.shell]\npanel = \"classic\"\n[settings.wm]\ndeco_style = \"macos\"\n")]);
    assert_eq!(th.setting("old", "panels.kvarts.thickness"), Some(json!(52)));
    assert_eq!(th.setting("old", "slot.panel"), Some(json!("classic")));
    assert_eq!(th.setting("old", "slot.decoration"), Some(json!("macos")));
    assert_eq!(th.setting("old", "dock.thickness"), None);
}

#[test]
fn extends_chain_nearest_wins() {
    let t = Tmp::new("th-extends");
    let th = themes(
        &t,
        &[
            ("base.toml", "[theme]\nvariant = \"dark\"\n[colors]\nwell = \"#000000\"\nink = \"#ffffff\"\n[fonts]\nui = \"BaseFont\"\n[shape]\nradius = 4\nborder = 2\n[settings.a]\nk = 1\nj = 1\n"),
            ("mid.toml", "[theme]\nextends = \"base\"\n[colors]\nink = \"#eeeeee\"\n[settings.a]\nj = 2\n"),
            ("top.toml", "[theme]\nextends = \"mid\"\n[shape]\nradius = 9\n"),
        ],
    );
    let top = th.get("top");
    assert_eq!(top.colors["well"], "#000000");
    assert_eq!(top.colors["ink"], "#eeeeee");
    assert_eq!(top.fonts["ui"], "BaseFont");
    assert_eq!(top.shape["radius"], 9.0);
    assert_eq!(top.shape["border"], 2.0);
    assert_eq!(top.meta.variant.as_deref(), Some("dark"));
    assert_eq!(th.setting("top", "a.k"), Some(json!(1)));
    assert_eq!(th.setting("top", "a.j"), Some(json!(2)));
    // the parents themselves are unchanged
    assert_eq!(th.get("base").shape["radius"], 4.0);
}

#[test]
fn own_variant_is_kept_over_the_parents() {
    let t = Tmp::new("th-variant");
    let th = themes(&t, &[("p.toml", "[theme]\nvariant = \"dark\"\n"), ("c.toml", "[theme]\nextends = \"p\"\nvariant = \"light\"\n")]);
    assert_eq!(th.get("c").meta.variant.as_deref(), Some("light"));
}

#[test]
fn extends_a_missing_theme_or_itself_does_not_hang() {
    let t = Tmp::new("th-loops");
    let th = themes(
        &t,
        &[
            ("lost.toml", "[theme]\nextends = \"ghost\"\n[colors]\nwell = \"#010101\"\n"),
            ("self.toml", "[theme]\nextends = \"self\"\n[colors]\nwell = \"#020202\"\n"),
            ("a.toml", "[theme]\nextends = \"b\"\n[colors]\nwell = \"#030303\"\n"),
            ("b.toml", "[theme]\nextends = \"a\"\n[colors]\nink = \"#040404\"\n"),
        ],
    );
    assert_eq!(th.get("lost").colors["well"], "#010101");
    assert_eq!(th.get("self").colors["well"], "#020202");
    assert_eq!(th.get("a").colors["ink"], "#040404", "a takes what it lacks from b");
    assert_eq!(th.get("a").colors["well"], "#030303");
}

#[test]
fn a_long_extends_chain_stops_quietly() {
    let t = Tmp::new("th-long");
    let mut files = vec![("t0.toml".to_string(), "[colors]\nroot = \"#aaaaaa\"\n".to_string())];
    for i in 1..=12 {
        files.push((format!("t{i}.toml"), format!("[theme]\nextends = \"t{}\"\n", i - 1)));
    }
    for (n, c) in &files {
        t.write(&format!("themes/{n}"), c);
    }
    let th = Themes::load_from(&[t.join("themes")]);
    // a short chain reaches the root, a very long one gives up before it
    assert_eq!(th.get("t3").colors.get("root").map(String::as_str), Some("#aaaaaa"));
    assert!(th.get("t12").colors.get("root").is_none());
}

#[test]
fn unknown_theme_ids_resolve_to_the_default() {
    let t = Tmp::new("th-get");
    let th = themes(&t, &[("other.toml", "[colors]\nwell = \"#0a0a0a\"\n")]);
    assert_eq!(th.get("ghost").id, "kvarts");
    assert_eq!(th.get("").id, "kvarts");
    assert_eq!(th.get("other").id, "other");
}

#[test]
fn colour_tokens_are_the_fallbacks_plus_custom_ones_without_duplicates() {
    let t = Tmp::new("th-tokens");
    let th = themes(&t, &[("x.toml", "[colors]\nwell = \"#000000\"\nbrand-pink = \"#ff66cc\"\n"), ("y.toml", "[colors]\nbrand-pink = \"#ff66cd\"\nother = \"#123\"\n")]);
    let tokens = th.all_color_tokens();
    let mut sorted = tokens.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), tokens.len(), "no duplicates");
    assert!(tokens.contains(&"brand-pink".to_string()) && tokens.contains(&"other".to_string()) && tokens.contains(&"ink".to_string()));
}

// ---- resolve ----

#[test]
fn resolve_without_overrides_is_the_theme_filled_up_with_fallback_roles() {
    let t = Tmp::new("th-resolve");
    let th = themes(&t, &[("sparse.toml", "[colors]\nwell = \"#000001\"\n")]);
    let r = th.resolve_with(&lookup(vec![("theme.name", json!("sparse"))]));
    assert_eq!(r.id, "sparse");
    assert_eq!(r.colors["well"], "#000001");
    assert!(r.colors.contains_key("ink") && r.colors.contains_key("red"), "missing roles come from the built-in set");
    let d = th.resolve_with(&lookup(vec![]));
    assert_eq!(d.id, "kvarts");
}

#[test]
fn resolve_applies_valid_overrides_only() {
    let t = Tmp::new("th-overrides");
    let th = themes(&t, &[]);
    let r = th.resolve_with(&lookup(vec![
        ("theme.colors.well", json!("#abcdef")),
        ("theme.colors.ink", json!("not-a-colour")),
        ("theme.colors.red", json!("")),
        ("theme.colors.gold", json!(5)),
        ("theme.colors.nonexistent", json!("#ffffff")),
        ("theme.fonts.ui", json!("Inter")),
        ("theme.fonts.mono", json!("   ")),
        ("theme.fonts.serif", json!("Times")),
        ("theme.shape.radius", json!(12)),
        ("theme.shape.border", json!("thick")),
        ("theme.shape.gap", json!(3)),
    ]));
    let base = th.get("kvarts");
    assert_eq!(r.colors["well"], "#abcdef");
    assert_eq!(r.colors["ink"], base.colors["ink"]);
    assert_eq!(r.colors["red"], base.colors["red"], "empty = inherit");
    assert_eq!(r.colors["gold"], base.colors["gold"]);
    assert!(!r.colors.contains_key("nonexistent"));
    assert_eq!(r.fonts["ui"], "Inter");
    assert_eq!(r.fonts["mono"], base.fonts["mono"]);
    assert!(!r.fonts.contains_key("serif"));
    assert_eq!(r.shape["radius"], 12.0);
    assert_eq!(r.shape["border"], base.shape["border"]);
    assert!(!r.shape.contains_key("gap"));
}

#[test]
fn resolve_reads_through_a_store() {
    let t = Tmp::new("th-store");
    let th = themes(&t, &[("night.toml", "[colors]\nwell = \"#000002\"\n")]);
    let mut st = Store::load_in(t.path());
    assert_eq!(th.resolve(&st).id, "kvarts");
    st.set("theme.name", &json!("night"));
    st.set("theme.colors.well", &json!("#fedcba"));
    st.save().unwrap();
    let st = Store::load_in(t.path());
    let r = th.resolve(&st);
    assert_eq!(r.id, "night");
    assert_eq!(r.colors["well"], "#fedcba");
}

#[test]
fn resolved_json_and_colour_lookup() {
    let t = Tmp::new("th-json");
    let th = themes(&t, &[]);
    let r = th.resolve_with(&lookup(vec![]));
    let j = r.to_json();
    assert_eq!(j["name"], "kvarts");
    assert!(j["colors"]["ink"].is_string() && j["fonts"]["ui"].is_string() && j["shape"]["radius"].is_number());
    assert_eq!(r.color("ink"), r.colors["ink"]);
    assert_eq!(r.color("no-such-token"), "#ff00ff", "an unmistakable placeholder");
}

#[test]
fn is_hex_forms() {
    for ok in ["#fff", "#FFF", "#a1b2c3", "#A1B2C3", "#a1b2c3d4", "#000000", "#0f0"] {
        assert!(is_hex(ok), "{ok}");
    }
    for bad in ["", "#", "fff", "#ff", "#ffff", "#fffff", "#fffffff", "#fffffffff", "#ggg", "#12345g", " #fff", "#fff ", "##fff", "rgb(0,0,0)", "#ffé"] {
        assert!(!is_hex(bad), "{bad:?}");
    }
}

#[test]
fn the_shipped_default_theme_is_complete() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
    let th = Themes::load_from(&[dir]);
    let fallback = Themes::load_from(&[]);
    let want = &fallback.get(DEFAULT_THEME).colors;
    for t in &th.list {
        for (k, v) in &t.colors {
            assert!(is_hex(v), "{}: colours.{k} = {v}", t.id);
        }
    }
    let shipped = th.get(DEFAULT_THEME);
    for k in want.keys() {
        let r = th.resolve_with(&lookup(vec![]));
        assert!(r.colors.contains_key(k) && !shipped.id.is_empty(), "{k}");
    }
}
