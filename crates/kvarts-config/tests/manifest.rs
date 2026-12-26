//! `kvarts.toml` / `meta.toml` package manifests.
mod common;
use common::Tmp;
use kvarts_config::manifest::*;

fn parse(t: &str) -> Manifest {
    Manifest::parse(t, false).unwrap()
}

#[test]
fn empty_manifest_has_defaults() {
    let m = parse("");
    assert_eq!(m.id, "");
    assert_eq!(m.version, "");
    assert_eq!(m.api, None);
    assert_eq!(m.api(), API);
    assert_eq!(m.slot, "");
    assert!(m.description.is_none());
    assert_eq!(m.author, "");
    assert_eq!(m.source, "");
    assert!(m.permissions.is_empty() && m.requires.is_empty());
    assert_eq!(m.order, None);
    assert!(m.extra.is_empty());
    assert!(!m.legacy && m.error.is_none() && !m.id_from_folder);
}

#[test]
fn every_documented_key_is_read() {
    let m = parse(
        r#"
id = "my-panel"
version = "1.2.0"
api = 1
slot = "panel"
name = { en = "My panel", ru = "Моя панель" }
description = { en = "desc", ru = "описание" }
author = "you"
source = "https://example.org/x"
permissions = ["windows.control", "media"]
requires = ["other-package", "more"]
order = 10
"#,
    );
    assert_eq!(m.id, "my-panel");
    assert_eq!(m.version, "1.2.0");
    assert_eq!(m.name.get("en"), "My panel");
    assert_eq!(m.name.get("ru"), "Моя панель");
    assert_eq!(m.description.as_ref().unwrap().get("ru"), "описание");
    assert_eq!(m.author, "you");
    assert_eq!(m.source, "https://example.org/x");
    assert_eq!(m.permissions, ["windows.control", "media"]);
    assert_eq!(m.requires, ["other-package", "more"]);
    assert_eq!(m.order, Some(10));
    assert!(m.extra.is_empty(), "known keys are not slot extras: {:?}", m.extra);
}

#[test]
fn name_may_be_a_plain_string() {
    let m = parse("name = \"Plain\"\n");
    assert_eq!(m.name.get("xx-nowhere"), "Plain");
}

#[test]
fn name_map_falls_back_to_en_then_first() {
    let m = parse("name = { en = \"E\", ru = \"Р\" }\n");
    assert_eq!(m.name.get("de"), "E");
    let m = parse("name = { ru = \"Р\" }\n");
    assert_eq!(m.name.get("de"), "Р");
}

#[test]
fn unknown_keys_and_tables_land_in_extra() {
    let m = parse("custom = 3\nlist = [1, 2]\n[frame]\ntitle_h = 30\n[frame.inner]\nx = \"y\"\n");
    assert_eq!(m.extra["custom"].as_integer(), Some(3));
    assert_eq!(m.extra["list"].as_array().unwrap().len(), 2);
    assert_eq!(m.extra["frame"]["title_h"].as_integer(), Some(30));
    assert_eq!(m.extra["frame"]["inner"]["x"].as_str(), Some("y"));
    assert_eq!(m.extra.len(), 3);
}

#[test]
fn malformed_manifests_are_errors() {
    for bad in ["id = [", "api = \"one\"", "api = -1", "api = 1.5", "permissions = \"media\"", "permissions = [1]", "order = \"x\"", "name = 5", "id = 5", "slot = []"] {
        assert!(Manifest::parse(bad, false).is_err(), "{bad:?} should not parse");
    }
}

#[test]
fn legacy_flag_is_kept_and_sets_api_zero() {
    let m = Manifest::parse("", true).unwrap();
    assert!(m.legacy);
    assert_eq!(m.api(), 0);
    assert_eq!(m.problem("panels"), Some(Problem::TooOld(0)));
    // a legacy manifest that says api = 1 is believed
    let m = Manifest::parse("api = 1\n", true).unwrap();
    assert_eq!(m.api(), 1);
    assert_eq!(m.problem("panels"), None);
}

#[test]
fn explicit_api_zero_is_too_old_even_when_not_legacy() {
    assert_eq!(parse("api = 0\n").problem("panels"), Some(Problem::TooOld(0)));
}

#[test]
fn problem_boundaries_of_the_api() {
    assert_eq!(parse(&format!("api = {API}\n")).problem("panels"), None);
    assert_eq!(parse(&format!("api = {}\n", API + 1)).problem("panels"), Some(Problem::TooNew(API + 1)));
    assert_eq!(parse(&format!("api = {}\n", u32::MAX)).problem("panels"), Some(Problem::TooNew(u32::MAX)));
    assert!(MIN_API <= API);
}

#[test]
fn error_wins_over_everything_else() {
    let m = Manifest { error: Some("boom".into()), api: Some(99), slot: "launcher".into(), ..Default::default() };
    assert_eq!(m.problem("panels"), Some(Problem::Broken("boom".into())));
}

#[test]
fn api_problem_wins_over_wrong_slot() {
    let m = parse(&format!("api = {}\nslot = \"launcher\"\n", API + 1));
    assert_eq!(m.problem("panels"), Some(Problem::TooNew(API + 1)));
}

#[test]
fn slot_check_is_skipped_for_empty_slot_and_foreign_kinds() {
    assert_eq!(parse("").problem("panels"), None);
    // icon themes etc. are not Kvarts kinds: any slot value is fine
    assert_eq!(parse("slot = \"whatever\"\n").problem("icons"), None);
    assert_eq!(parse("slot = \"whatever\"\n").problem(""), None);
}

#[test]
fn wrong_slot_names_both_sides() {
    let p = parse("slot = \"launcher\"\n").problem("panels").unwrap();
    assert_eq!(p, Problem::WrongSlot("launcher".into(), "panel"));
    let text = p.text("en");
    assert!(text.contains("launcher") && text.contains("panel"), "{text}");
}

#[test]
fn slot_of_kind_covers_every_shell_kind() {
    for kind in kvarts_config::packages::SHELL_KINDS {
        assert!(slot_of_kind(kind).is_some(), "{kind}");
    }
    assert_eq!(slot_of_kind("panels"), Some("panel"));
    assert_eq!(slot_of_kind("panel-parts"), Some("panel-part"));
    assert_eq!(slot_of_kind("animations"), Some("animation"));
    assert_eq!(slot_of_kind("decorations"), Some("decoration"));
    assert_eq!(slot_of_kind("notifications"), Some("notifications"));
    assert_eq!(slot_of_kind("icons"), None);
    assert_eq!(slot_of_kind(""), None);
    assert_eq!(slot_of_kind("Panels"), None, "kinds are case sensitive");
}

#[test]
fn slot_of_kind_is_injective() {
    let mut seen = std::collections::HashSet::new();
    for kind in kvarts_config::packages::SHELL_KINDS {
        assert!(seen.insert(slot_of_kind(kind).unwrap()), "{kind} shares a slot");
    }
}

#[test]
fn permissions_are_unique_and_labelled() {
    let mut seen = std::collections::HashSet::new();
    for p in PERMISSIONS {
        assert!(seen.insert(p), "duplicate {p}");
        assert_ne!(permission_label(p), p, "{p} has no label");
        assert!(!permission_label(p).is_empty());
    }
}

#[test]
fn unknown_permission_label_is_itself() {
    assert_eq!(permission_label("teleport"), "teleport");
    assert_eq!(permission_label(""), "");
}

#[test]
fn permission_list_joins_in_order() {
    let l = permission_list(&["media".into(), "teleport".into(), "audio".into()], "en");
    assert_eq!(l, format!("{}, teleport, {}", permission_label("media"), permission_label("audio")));
    assert_eq!(permission_list(&[], "en"), "");
}

#[test]
fn unknown_permissions_keep_order_and_duplicates() {
    let m = parse("permissions = [\"b\", \"media\", \"a\", \"b\"]\n");
    assert_eq!(m.unknown_permissions(), ["b", "a", "b"]);
    assert!(parse("permissions = []\n").unknown_permissions().is_empty());
    // permissions are exact strings
    assert_eq!(parse("permissions = [\"Media\"]\n").unknown_permissions(), ["Media"]);
}

#[test]
fn valid_ids() {
    for ok in ["a", "my-panel", "my_panel", "a.b", "Привет", "a b", "..a", "a.."] {
        assert!(Manifest::valid_id(ok), "{ok:?}");
    }
    for bad in ["", ".", "..", "../x", "a/b", "/abs", "a\\b", "x/", "..\\x"] {
        assert!(!Manifest::valid_id(bad), "{bad:?}");
    }
}

#[test]
fn problem_display_matches_english_text() {
    for p in [Problem::Broken("e".into()), Problem::TooNew(7), Problem::TooOld(0), Problem::WrongSlot("a".into(), "panel")] {
        assert_eq!(p.to_string(), p.text("en"));
    }
    assert!(Problem::Broken("bad thing".into()).text("en").contains("bad thing"));
    let t = Problem::TooNew(7).text("en");
    assert!(t.contains('7') && t.contains(&API.to_string()), "{t}");
    let t = Problem::TooOld(0).text("en");
    assert!(t.contains(&MIN_API.to_string()), "{t}");
    for p in [Problem::TooNew(7), Problem::TooOld(0), Problem::WrongSlot("a".into(), "b")] {
        assert!(!p.text("en").contains('{'), "unfilled placeholder: {}", p.text("en"));
    }
}

// ---- reading from a folder ----

#[test]
fn read_without_manifest_is_none() {
    let t = Tmp::new("m-none");
    assert!(Manifest::read(t.path()).is_none());
    assert!(!is_package(t.path()));
    assert!(file_in(t.path()).is_none());
    assert!(Manifest::read(&t.join("missing")).is_none());
}

#[test]
fn read_defaults_id_to_the_folder_name() {
    let t = Tmp::new("m-id");
    t.write("my-pkg/kvarts.toml", "api = 1\n");
    let m = Manifest::read(&t.join("my-pkg")).unwrap();
    assert_eq!(m.id, "my-pkg");
    assert!(m.id_from_folder);
    t.write("other/kvarts.toml", "id = \"declared\"\n");
    let m = Manifest::read(&t.join("other")).unwrap();
    assert_eq!(m.id, "declared");
    assert!(!m.id_from_folder);
}

#[test]
fn read_prefers_kvarts_toml_over_meta_toml() {
    let t = Tmp::new("m-both");
    t.write("p/kvarts.toml", "id = \"new\"\n");
    t.write("p/meta.toml", "id = \"old\"\n");
    let m = Manifest::read(&t.join("p")).unwrap();
    assert_eq!(m.id, "new");
    assert!(!m.legacy);
    assert_eq!(file_in(&t.join("p")).unwrap().file_name().unwrap(), FILE);
}

#[test]
fn read_legacy_meta_toml() {
    let t = Tmp::new("m-legacy");
    t.write("old/meta.toml", "name = \"Old\"\norder = 5\n");
    assert!(is_package(&t.join("old")));
    let m = Manifest::read(&t.join("old")).unwrap();
    assert!(m.legacy);
    assert_eq!(m.api(), 0);
    assert_eq!(m.id, "old");
    assert_eq!(m.problem("panels"), Some(Problem::TooOld(0)));
    assert_eq!(file_in(&t.join("old")).unwrap().file_name().unwrap(), LEGACY_FILE);
}

#[test]
fn read_broken_manifest_still_yields_an_entry() {
    let t = Tmp::new("m-broken");
    t.write("bad/kvarts.toml", "id = [");
    let m = Manifest::read(&t.join("bad")).unwrap();
    assert_eq!(m.id, "bad");
    let e = m.error.clone().expect("error is set");
    assert!(e.contains("kvarts.toml"), "{e}");
    assert!(matches!(m.problem("panels"), Some(Problem::Broken(_))));
    // a broken legacy file keeps its legacy flag
    t.write("badold/meta.toml", "= nonsense");
    let m = Manifest::read(&t.join("badold")).unwrap();
    assert!(m.legacy && m.error.is_some());
}

#[test]
fn read_empty_file_is_a_valid_manifest() {
    let t = Tmp::new("m-empty");
    t.write("e/kvarts.toml", "");
    let m = Manifest::read(&t.join("e")).unwrap();
    assert!(m.error.is_none());
    assert_eq!(m.problem("panels"), None);
}

#[test]
fn a_directory_named_like_the_manifest_is_not_a_package() {
    let t = Tmp::new("m-dir");
    std::fs::create_dir_all(t.join("p/kvarts.toml")).unwrap();
    assert!(!is_package(&t.join("p")));
}

#[test]
fn name_text_with_context_deserialises() {
    let m = parse("name = { text = \"Connect\", context = \"section\" }\n");
    // no catalog has it: the English text is shown
    assert_eq!(m.name.get("en"), "Connect");
}
