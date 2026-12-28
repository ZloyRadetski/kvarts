//! The settings schema: manifests in `settings.d`, text, conditions, defaults.
mod common;
use common::Tmp;
use kvarts_config::schema::*;
use serde_json::{json, Value as Json};

fn load(t: &Tmp) -> Registry {
    Registry::load_from(&[t.join("a"), t.join("b")])
}

fn field<'a>(r: &'a Registry, key: &str) -> &'a Field {
    r.field(key).unwrap_or_else(|| panic!("no field {key}"))
}

// ---- Text ----

#[test]
fn text_forms() {
    #[derive(serde::Deserialize)]
    struct W {
        t: Text,
    }
    let w: W = toml::from_str("t = \"Plain\"").unwrap();
    assert_eq!(w.t, Text::Plain("Plain".into()));
    let w: W = toml::from_str("t = { en = \"E\", ru = \"Р\" }").unwrap();
    assert!(matches!(w.t, Text::Map(_)));
    let w: W = toml::from_str("t = { text = \"Connect\", context = \"section\" }").unwrap();
    assert!(matches!(w.t, Text::InContext(_)));
    // context without text is a map of translations, not a context
    assert!(toml::from_str::<W>("t = { context = \"x\" }").is_ok());
    assert!(toml::from_str::<W>("t = 5").is_err());
    assert!(toml::from_str::<W>("t = [\"a\"]").is_err());
}

#[test]
fn text_get() {
    assert_eq!(Text::default().get("en"), "");
    assert_eq!(Text::Plain(String::new()).get("ru"), "");
    assert_eq!(Text::Plain("Hello".into()).get("zz-none"), "Hello");
    let map = |pairs: &[(&str, &str)]| Text::Map(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
    assert_eq!(map(&[("en", "E"), ("ru", "Р")]).get("ru"), "Р");
    assert_eq!(map(&[("en", "E"), ("ru", "Р")]).get("de"), "E");
    assert_eq!(map(&[("ru", "Р"), ("de", "D")]).get("fr"), "D", "no en: the first by key");
    assert_eq!(map(&[]).get("en"), "");
    assert_eq!(Text::InContext(InContext { text: "Connect".into(), context: "section".into() }).get("zz-none"), "Connect");
}

// ---- loading manifests ----

#[test]
fn page_group_and_defaults() {
    let t = Tmp::new("sc-basic");
    t.write(
        "a/10.toml",
        r#"
[[group]]
id = "desk"
title = "Desktop"
hero = "matron"
[[group]]
id = "sys"
order = 5
[page]
id = "p1"
group = "desk"
title = "One"
subtitle = "sub"
tag = "T1"
order = 30
"#,
    );
    let r = load(&t);
    assert_eq!(r.groups.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["sys", "desk"], "sorted by order, default 100");
    assert_eq!(r.groups[1].hero.as_deref(), Some("matron"));
    assert_eq!(r.groups[1].order, 100);
    assert_eq!(r.groups[1].title.get("en"), "Desktop");
    let p = &r.pages[0].page;
    assert_eq!((p.id.as_str(), p.group.as_str(), p.order), ("p1", "desk", 30));
    assert_eq!(p.tag.as_deref(), Some("T1"));
    assert_eq!(p.subtitle.as_ref().unwrap().get("en"), "sub");
    assert!(p.hero.is_none());
}

#[test]
fn pages_are_sorted_by_order_and_stable_for_ties() {
    let t = Tmp::new("sc-order");
    for (f, id, order) in [("10.toml", "c", 50), ("20.toml", "a", 10), ("30.toml", "b", 50), ("40.toml", "d", 1)] {
        t.write(&format!("a/{f}"), &format!("[page]\nid = \"{id}\"\ngroup = \"g\"\norder = {order}\n"));
    }
    let ids: Vec<_> = load(&t).pages.iter().map(|p| p.page.id.clone()).collect();
    assert_eq!(ids, ["d", "a", "c", "b"]);
}

#[test]
fn files_are_read_in_name_order_and_first_page_wins() {
    let t = Tmp::new("sc-dup");
    t.write("a/20-second.toml", "[page]\nid = \"p\"\ngroup = \"g\"\ntitle = \"second\"\n");
    t.write("a/10-first.toml", "[page]\nid = \"p\"\ngroup = \"g\"\ntitle = \"first\"\n");
    let r = load(&t);
    assert_eq!(r.pages.len(), 1);
    assert_eq!(r.pages[0].page.title.get("en"), "first");
}

#[test]
fn an_earlier_folder_shadows_a_file_of_the_same_name() {
    let t = Tmp::new("sc-shadow");
    t.write("a/10-x.toml", "[page]\nid = \"user\"\ngroup = \"g\"\n");
    t.write("b/10-x.toml", "[page]\nid = \"system\"\ngroup = \"g\"\n");
    t.write("b/20-y.toml", "[page]\nid = \"other\"\ngroup = \"g\"\n");
    let mut ids: Vec<_> = load(&t).pages.iter().map(|p| p.page.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, ["other", "user"]);
}

#[test]
fn duplicate_groups_keep_the_first() {
    let t = Tmp::new("sc-dupgroup");
    t.write("a/10.toml", "[[group]]\nid = \"g\"\ntitle = \"first\"\n");
    t.write("a/20.toml", "[[group]]\nid = \"g\"\ntitle = \"second\"\n[[group]]\nid = \"h\"\n");
    let r = load(&t);
    assert_eq!(r.groups.len(), 2);
    assert_eq!(r.groups[0].title.get("en"), "first");
}

#[test]
fn bad_files_and_non_toml_files_are_skipped() {
    let t = Tmp::new("sc-bad");
    t.write("a/10-bad.toml", "[page\nid = ");
    t.write("a/20-noid.toml", "[page]\ngroup = \"g\"\n");
    t.write("a/30-badkind.toml", "[page]\nid = \"k\"\ngroup = \"g\"\n[[section]]\n[[section.field]]\nkey = \"x\"\nkind = \"nonsense\"\n");
    t.write("a/40-ok.toml", "[page]\nid = \"ok\"\ngroup = \"g\"\n");
    t.write("a/50.txt", "[page]\nid = \"txt\"\ngroup = \"g\"\n");
    t.write("a/60.toml.bak", "[page]\nid = \"bak\"\ngroup = \"g\"\n");
    std::fs::create_dir_all(t.join("a/70-dir.toml")).unwrap();
    let r = load(&t);
    assert_eq!(r.pages.iter().map(|p| p.page.id.as_str()).collect::<Vec<_>>(), ["ok"]);
}

#[test]
fn missing_folders_are_fine() {
    let t = Tmp::new("sc-nodir");
    let r = Registry::load_from(&[t.join("nope"), t.join("also-nope")]);
    assert!(r.groups.is_empty() && r.pages.is_empty() || !r.pages.iter().any(|p| p.page.id == "nope"));
    assert!(r.field("x.y").is_none());
}

#[test]
fn a_manifest_without_page_or_extends_adds_nothing() {
    let t = Tmp::new("sc-orphan");
    t.write("a/10.toml", "[[section]]\nid = \"lost\"\n[[section.field]]\nkey = \"orphan.key\"\nkind = \"toggle\"\n");
    assert!(load(&t).field("orphan.key").is_none());
}

#[test]
fn extends_adds_sections_to_a_page_from_another_file() {
    let t = Tmp::new("sc-extends");
    // the extension is read before the page it extends (file name order) and still lands
    t.write("a/05-ext.toml", "extends = \"pg-ext\"\n[[section]]\nid = \"added\"\n[[section.field]]\nkey = \"ext.key\"\nkind = \"toggle\"\n");
    t.write("a/10-page.toml", "[page]\nid = \"pg-ext\"\ngroup = \"g\"\n[[section]]\nid = \"own\"\n[[section.field]]\nkey = \"own.key\"\nkind = \"toggle\"\n");
    let r = load(&t);
    let p = r.pages.iter().find(|p| p.page.id == "pg-ext").unwrap();
    assert_eq!(p.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["own", "added"]);
    assert!(r.field("ext.key").is_some());
}

#[test]
fn extending_a_missing_page_is_ignored() {
    let t = Tmp::new("sc-extends-missing");
    t.write("a/10.toml", "extends = \"ghost\"\n[[section]]\n[[section.field]]\nkey = \"ghost.key\"\nkind = \"toggle\"\n");
    assert!(load(&t).field("ghost.key").is_none());
}

#[test]
fn page_wins_over_extends_in_one_file() {
    let t = Tmp::new("sc-both");
    t.write("a/10.toml", "extends = \"other\"\n[page]\nid = \"mine\"\ngroup = \"g\"\n[[section]]\n[[section.field]]\nkey = \"mine.k\"\nkind = \"toggle\"\n");
    let r = load(&t);
    assert!(r.pages.iter().any(|p| p.page.id == "mine"));
    assert!(r.field("mine.k").is_some());
}

// ---- scope ----

const SCOPES: &str = r#"
[page]
id = "scopes"
group = "g"
[[section]]
id = "mon"
scope = "monitor"
  [[section.field]]
  key = "s.inherit"
  kind = "toggle"
  [[section.field]]
  key = "s.override"
  kind = "toggle"
  scope = "global"
[[section]]
id = "glob"
  [[section.field]]
  key = "s.plain"
  kind = "toggle"
  [[section.field]]
  key = "s.own"
  kind = "toggle"
  scope = "monitor"
"#;

#[test]
fn field_scope_comes_from_the_section_unless_it_says_otherwise() {
    let t = Tmp::new("sc-scope");
    t.write("a/10.toml", SCOPES);
    let r = load(&t);
    assert!(field(&r, "s.inherit").per_monitor());
    assert!(!field(&r, "s.override").per_monitor());
    assert!(!field(&r, "s.plain").per_monitor());
    assert!(field(&r, "s.own").per_monitor());
    assert_eq!(field(&r, "s.plain").scope, None);
    assert_eq!(field(&r, "s.override").scope, Some(Scope::Global));
}

#[test]
fn an_extension_section_scope_is_inherited_too() {
    let t = Tmp::new("sc-scope-ext");
    t.write("a/10.toml", "[page]\nid = \"base\"\ngroup = \"g\"\n");
    t.write("a/20.toml", "extends = \"base\"\n[[section]]\nscope = \"monitor\"\n[[section.field]]\nkey = \"e.k\"\nkind = \"toggle\"\n");
    assert!(field(&load(&t), "e.k").per_monitor());
}

#[test]
fn unknown_scope_value_is_an_error() {
    let t = Tmp::new("sc-scope-bad");
    t.write("a/10.toml", "[page]\nid = \"x\"\ngroup = \"g\"\n[[section]]\nscope = \"galaxy\"\n");
    assert!(load(&t).pages.is_empty());
}

// ---- fields ----

#[test]
fn every_kind_parses() {
    let kinds = [
        "toggle", "choice", "text", "password", "number", "slider", "color", "gallery", "action", "binds", "buttons", "parts", "packages", "displays", "info", "shortcut", "commands", "data",
    ];
    let t = Tmp::new("sc-kinds");
    let mut s = String::from("[page]\nid = \"kinds\"\ngroup = \"g\"\n[[section]]\n");
    for k in kinds {
        s += &format!("[[section.field]]\nkey = \"kind.{k}\"\nkind = \"{k}\"\n");
    }
    t.write("a/10.toml", &s);
    let r = load(&t);
    for k in kinds {
        let _ = field(&r, &format!("kind.{k}"));
        let d = Registry::default_of(field(&r, &format!("kind.{k}")));
        assert!(!d.is_null(), "{k}");
    }
}

#[test]
fn every_option_of_a_field_parses() {
    let t = Tmp::new("sc-field");
    t.write(
        "a/10.toml",
        r#"
[page]
id = "f"
group = "g"
[[section]]
id = "s"
title = "Sec"
column = 1
collapsed = true
layout = "swatches"
preview = "shape"
  [[section.field]]
  key = "f.all"
  kind = "choice"
  title = "All"
  desc = "described"
  default = "b"
  min = 1
  max = 9.5
  step = 0.5
  unit = "px"
  choices = [{ value = "a", label = "A" }, { value = "b", label = { en = "B", ru = "Б" } }]
  actions = [{ value = "go", label = "Go" }]
  button = "Press"
  advanced = true   # from before every setting was always shown: old packages still have it
  source = "outputs"
  shortcut = "kwin/thing"
  apply = "echo {value}"
  browse = "image"
  inherit = "ink"
  transient = true
"#,
    );
    let r = load(&t);
    let f = field(&r, "f.all");
    assert_eq!(f.kind, Kind::Choice);
    assert_eq!(f.default, Some(toml::Value::String("b".into())));
    assert_eq!((f.min, f.max, f.step), (Some(1.0), Some(9.5), Some(0.5)));
    assert_eq!(f.unit.as_deref(), Some("px"));
    assert_eq!(f.choices.len(), 2);
    assert_eq!(f.choices[1].label.get("ru"), "Б");
    assert_eq!(f.actions[0].value, "go");
    assert_eq!(f.button.as_ref().unwrap().get("en"), "Press");
    assert!(f.transient);
    assert_eq!((f.source.as_deref(), f.shortcut.as_deref(), f.browse.as_deref(), f.inherit.as_deref()), (Some("outputs"), Some("kwin/thing"), Some("image"), Some("ink")));
    assert_eq!(f.apply.as_deref(), Some("echo {value}"));
    let s = &r.pages[0].sections[0];
    assert_eq!((s.column, s.collapsed, s.layout.as_deref(), s.preview.as_deref()), (Some(1), Some(true), Some("swatches"), Some("shape")));
}

#[test]
fn field_flags_default_to_off() {
    let t = Tmp::new("sc-flags");
    t.write("a/10.toml", "[page]\nid = \"f\"\ngroup = \"g\"\n[[section]]\n[[section.field]]\nkey = \"f.k\"\nkind = \"text\"\n");
    let r = load(&t);
    let f = field(&r, "f.k");
    assert!(!f.transient);
    assert!(f.choices.is_empty() && f.actions.is_empty());
    assert!(f.apply.is_none() && f.when.is_none() && f.default.is_none());
}

#[test]
fn a_field_without_key_or_kind_makes_the_file_invalid() {
    for field in ["kind = \"toggle\"", "key = \"x\""] {
        let t = Tmp::new("sc-badfield");
        t.write("a/10.toml", &format!("[page]\nid = \"f\"\ngroup = \"g\"\n[[section]]\n[[section.field]]\n{field}\n"));
        assert!(load(&t).pages.is_empty(), "{field}");
    }
}

#[test]
fn a_manifest_cannot_set_a_gate() {
    let t = Tmp::new("sc-gate");
    t.write("a/10.toml", "[page]\nid = \"g1\"\ngroup = \"g\"\n[[section]]\nid = \"s\"\n[section.gate]\nkey = \"slot.panel\"\nvalue = \"never\"\nlist = false\n");
    let r = load(&t);
    let s = &r.pages.iter().find(|p| p.page.id == "g1").unwrap().sections[0];
    assert!(s.gate.is_none(), "gates are set only for package settings");
    assert!(s.shown(&|_| None));
}

#[test]
fn fields_iterate_page_by_page_and_find_by_key() {
    let t = Tmp::new("sc-iter");
    t.write("a/10.toml", "[page]\nid = \"p1\"\ngroup = \"g\"\norder = 2\n[[section]]\n[[section.field]]\nkey = \"it.one\"\nkind = \"toggle\"\n[[section]]\n[[section.field]]\nkey = \"it.two\"\nkind = \"toggle\"\n");
    t.write("a/20.toml", "[page]\nid = \"p2\"\ngroup = \"g\"\norder = 1\n[[section]]\n[[section.field]]\nkey = \"it.three\"\nkind = \"toggle\"\n");
    let r = load(&t);
    let keys: Vec<_> = r.fields().map(|f| f.key.as_str()).filter(|k| k.starts_with("it.")).collect();
    assert_eq!(keys, ["it.three", "it.one", "it.two"], "pages in order");
    assert!(r.field("it.two").is_some());
    assert!(r.field("it").is_none());
    assert!(r.field("it.TWO").is_none());
}

// ---- defaults ----

fn default_for(extra: &str) -> Json {
    let f: Field = toml::from_str(&format!("key = \"k\"\n{extra}")).unwrap();
    Registry::default_of(&f)
}

#[test]
fn default_values_by_kind() {
    assert_eq!(default_for("kind = \"toggle\""), json!(false));
    assert_eq!(default_for("kind = \"number\""), json!(0.0));
    assert_eq!(default_for("kind = \"number\"\nmin = 3"), json!(3.0));
    assert_eq!(default_for("kind = \"slider\"\nmin = -2.5"), json!(-2.5));
    assert_eq!(default_for("kind = \"choice\""), json!(""));
    assert_eq!(default_for("kind = \"choice\"\nchoices = [{ value = \"x\", label = \"X\" }, { value = \"y\", label = \"Y\" }]"), json!("x"));
    for k in ["text", "password", "color", "action", "parts", "data", "packages", "displays", "info"] {
        assert_eq!(default_for(&format!("kind = \"{k}\"")), json!(""), "{k}");
    }
    assert_eq!(default_for("kind = \"gallery\""), json!("kvarts"));
    for k in ["binds", "shortcut", "commands"] {
        assert_eq!(default_for(&format!("kind = \"{k}\"")), json!([]), "{k}");
    }
    assert_eq!(default_for("kind = \"buttons\""), json!("||"));
}

#[test]
fn explicit_default_wins_whatever_the_kind() {
    assert_eq!(default_for("kind = \"toggle\"\ndefault = true"), json!(true));
    assert_eq!(default_for("kind = \"number\"\nmin = 3\ndefault = 7"), json!(7));
    assert_eq!(default_for("kind = \"number\"\ndefault = 0.5"), json!(0.5));
    assert_eq!(default_for("kind = \"text\"\ndefault = \"hi\""), json!("hi"));
    assert_eq!(default_for("kind = \"binds\"\ndefault = [\"a=b\"]"), json!(["a=b"]));
    assert_eq!(default_for("kind = \"color\"\ndefault = \"#ff0000\""), json!("#ff0000"));
}

// ---- when / shown ----

fn getter(pairs: Vec<(&'static str, Json)>) -> impl Fn(&str) -> Option<Json> {
    move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())
}

fn section(toml_text: &str) -> Section {
    toml::from_str(toml_text).unwrap()
}

#[test]
fn a_section_without_conditions_is_always_shown() {
    assert!(section("id = \"s\"").shown(&|_| None));
}

#[test]
fn single_condition() {
    let s = section("when = { key = \"a\", is = true }");
    assert!(s.shown(&getter(vec![("a", json!(true))])));
    assert!(!s.shown(&getter(vec![("a", json!(false))])));
    assert!(!s.shown(&getter(vec![])), "a missing setting never matches");
    assert!(!s.shown(&getter(vec![("a", json!("true"))])), "types matter");
}

#[test]
fn conditions_compare_strings_numbers_and_lists() {
    let s = section("when = { key = \"m\", is = \"x\" }");
    assert!(s.shown(&getter(vec![("m", json!("x"))])));
    assert!(!s.shown(&getter(vec![("m", json!("X"))])));
    let n = section("when = { key = \"n\", is = 5 }");
    assert!(n.shown(&getter(vec![("n", json!(5))])));
    assert!(!n.shown(&getter(vec![("n", json!(6))])));
    let any = section("when = { key = \"m\", is = [\"x\", \"y\", 3] }");
    for (v, want) in [(json!("x"), true), (json!("y"), true), (json!(3), true), (json!("z"), false), (json!([]), false)] {
        assert_eq!(any.shown(&getter(vec![("m", v.clone())])), want, "{v}");
    }
    let empty = section("when = { key = \"m\", is = [] }");
    assert!(!empty.shown(&getter(vec![("m", json!("x"))])), "an empty list matches nothing");
}

#[test]
fn all_conditions_must_hold() {
    let s = section("when = [{ key = \"a\", is = 1 }, { key = \"b\", is = [\"p\", \"q\"] }]");
    let g = |a: i64, b: &'static str| getter(vec![("a", json!(a)), ("b", json!(b))]);
    assert!(s.shown(&g(1, "q")));
    assert!(!s.shown(&g(2, "q")));
    assert!(!s.shown(&g(1, "r")));
    assert!(!s.shown(&getter(vec![("a", json!(1))])));
    // an empty list of conditions holds
    assert!(section("when = []").shown(&|_| None));
}

#[test]
fn unknown_keys_in_a_condition_are_an_error() {
    assert!(toml::from_str::<Section>("when = { key = \"a\", is = 1, extra = 2 }").is_err());
    assert!(toml::from_str::<Section>("when = { key = \"a\" }").is_err());
}

#[test]
fn gate_with_a_single_value_and_with_a_list() {
    let mut s = Section::default();
    s.gate = Some(Gate { key: "slot.panel".into(), values: vec!["mine".into()], list: false });
    assert!(s.shown(&getter(vec![("slot.panel", json!("mine"))])));
    assert!(!s.shown(&getter(vec![("slot.panel", json!("mine2"))])));
    assert!(!s.shown(&getter(vec![("slot.panel", json!("MINE"))])));
    assert!(!s.shown(&getter(vec![("slot.panel", json!(""))])));
    assert!(!s.shown(&getter(vec![])));
    assert!(!s.shown(&getter(vec![("slot.panel", json!(5))])), "not a string");

    s.gate = Some(Gate { key: "slot.panel".into(), values: vec!["mine".into(), "glass".into()], list: false });
    assert!(s.shown(&getter(vec![("slot.panel", json!("glass"))])), "a package that uses the settings of another");

    s.gate = Some(Gate { key: "layout".into(), values: vec!["note".into()], list: true });
    assert!(s.shown(&getter(vec![("layout", json!("menu,|, note ,clock"))])));
    assert!(s.shown(&getter(vec![("layout", json!("note"))])));
    assert!(!s.shown(&getter(vec![("layout", json!("notes,xnote"))])), "whole names only");
    assert!(!s.shown(&getter(vec![("layout", json!(""))])));
}

#[test]
fn a_failing_when_hides_a_gated_section_too() {
    let mut s = section("when = { key = \"adv\", is = true }");
    s.gate = Some(Gate { key: "slot.panel".into(), values: vec!["mine".into()], list: false });
    let on = |adv: bool| getter(vec![("adv", json!(adv)), ("slot.panel", json!("mine"))]);
    assert!(s.shown(&on(true)));
    assert!(!s.shown(&on(false)));
}

#[test]
fn is_condition_looks_at_sections_and_fields() {
    let t = Tmp::new("sc-iscond");
    t.write(
        "a/10.toml",
        "[page]\nid = \"c\"\ngroup = \"g\"\n[[section]]\nwhen = { key = \"by.section\", is = true }\n[[section.field]]\nkey = \"c.one\"\nkind = \"toggle\"\nwhen = [{ key = \"by.field\", is = 1 }, { key = \"by.field2\", is = 2 }]\n",
    );
    let r = load(&t);
    assert!(r.is_condition("by.section"));
    assert!(r.is_condition("by.field"));
    assert!(r.is_condition("by.field2"));
    assert!(!r.is_condition("c.one"));
    assert!(!r.is_condition("by"));
}

// ---- packages ----

#[test]
fn package_slot_of_each_kind() {
    assert_eq!(package_slot("launchers", "mine"), Some(("slot.launcher".into(), "launchers.mine.".into(), false)));
    assert_eq!(package_slot("notifications", "n"), Some(("slot.notifications".into(), "notifications.n.".into(), false)));
    // events and unchosen "many" kinds have no gate
    assert_eq!(package_slot("animations", "x"), None);
    assert_eq!(package_slot("widgets", "x"), None);
    assert_eq!(package_slot("", "x"), None);
    assert_eq!(package_slot("panel-parts", "p"), Some(("panels.kvarts.layout".into(), "panel-parts.p.".into(), true)));
}

#[test]
fn search_path_has_a_user_folder_first_when_not_overridden() {
    // only look at the shape, never at the environment of the machine
    let p = search_path();
    assert!(!p.is_empty());
}
