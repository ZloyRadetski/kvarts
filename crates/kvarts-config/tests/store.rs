//! The profile store: dotted keys, layers, profiles, monitors, migration and atomic saves.
mod common;
use common::Tmp;
use kvarts_config::monitors::Monitor;
use kvarts_config::store::*;
use kvarts_config::{Registry, Store, Themes};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

const SCHEMA: &str = r#"
[[group]]
id = "g"
[page]
id = "storetest"
group = "g"
[[section]]
id = "place"
scope = "monitor"
  [[section.field]]
  key = "bar.size"
  kind = "number"
  default = 40
  [[section.field]]
  key = "bar.pinned"
  kind = "toggle"
  scope = "global"
  [[section.field]]
  key = "bar.nested.deep"
  kind = "slider"
  min = 5
  max = 50
[[section]]
id = "other"
  [[section.field]]
  key = "general.clock"
  kind = "toggle"
  [[section.field]]
  key = "general.mode"
  kind = "choice"
  choices = [{ value = "a", label = "A" }, { value = "b", label = "B" }]
  [[section.field]]
  key = "general.name"
  kind = "text"
  default = "anon"
"#;

fn registry(t: &Tmp) -> Registry {
    t.write("settings/10-store.toml", SCHEMA);
    Registry::load_from(&[t.join("settings")])
}

fn themes(t: &Tmp, files: &[(&str, &str)]) -> Themes {
    for (n, c) in files {
        t.write(&format!("themes/{n}"), c);
    }
    Themes::load_from(&[t.join("themes")])
}

// ---- get / set / remove ----

#[test]
fn set_and_get_nested_keys() {
    let t = Tmp::new("s-set");
    let mut st = Store::load_in(t.path());
    assert_eq!(st.get("a.b.c"), None);
    st.set("a.b.c", &json!(1));
    st.set("a.b.d", &json!("x"));
    st.set("top", &json!(true));
    assert_eq!(st.get("a.b.c"), Some(json!(1)));
    assert_eq!(st.get("a.b.d"), Some(json!("x")));
    assert_eq!(st.get("top"), Some(json!(true)));
    // a table is readable as an object
    assert_eq!(st.get("a.b"), Some(json!({ "c": 1, "d": "x" })));
    assert_eq!(st.get("a.x"), None);
    assert_eq!(st.get("a.b.c.too.deep"), None);
}

#[test]
fn set_overwrites_and_changes_type() {
    let t = Tmp::new("s-overwrite");
    let mut st = Store::load_in(t.path());
    st.set("k", &json!(1));
    st.set("k", &json!("one"));
    assert_eq!(st.get("k"), Some(json!("one")));
    st.set("k", &json!([1, 2, 3]));
    assert_eq!(st.get("k"), Some(json!([1, 2, 3])));
}

#[test]
fn a_scalar_in_the_way_becomes_a_table() {
    let t = Tmp::new("s-scalar");
    let mut st = Store::load_in(t.path());
    st.set("a", &json!(1));
    st.set("a.b", &json!(2));
    assert_eq!(st.get("a.b"), Some(json!(2)));
    assert_eq!(st.get("a"), Some(json!({ "b": 2 })));
}

#[test]
fn a_table_can_be_replaced_by_a_scalar() {
    let t = Tmp::new("s-replace-table");
    let mut st = Store::load_in(t.path());
    st.set("a.b", &json!(2));
    st.set("a", &json!("flat"));
    assert_eq!(st.get("a"), Some(json!("flat")));
    assert_eq!(st.get("a.b"), None);
}

#[test]
fn null_cannot_be_stored_and_changes_nothing() {
    let t = Tmp::new("s-null");
    let mut st = Store::load_in(t.path());
    st.set("k", &json!(5));
    st.set("k", &json!(null));
    assert_eq!(st.get("k"), Some(json!(5)), "TOML has no null");
    st.set("new.key", &json!(null));
    assert_eq!(st.get("new.key"), None);
}

#[test]
fn objects_and_mixed_arrays_as_values() {
    let t = Tmp::new("s-objects");
    let mut st = Store::load_in(t.path());
    st.set("o", &json!({ "x": 1, "y": { "z": [1, 2] } }));
    assert_eq!(st.get("o.y.z"), Some(json!([1, 2])));
    st.set("list", &json!(["a=b", "c=d"]));
    st.save().unwrap();
    assert_eq!(Store::load_in(t.path()).get("list"), Some(json!(["a=b", "c=d"])));
}

#[test]
fn remove_prunes_empty_parents_only() {
    let t = Tmp::new("s-remove");
    let mut st = Store::load_in(t.path());
    st.set("a.b.c", &json!(1));
    st.set("a.x", &json!(2));
    st.remove("a.b.c");
    assert_eq!(st.get("a.b"), None, "empty table removed");
    assert_eq!(st.get("a.x"), Some(json!(2)), "sibling stays");
    st.remove("a.x");
    assert_eq!(st.get("a"), None);
    // removing what is not there is fine
    st.remove("nothing.here");
    st.remove("a");
}

#[test]
fn remove_through_a_scalar_is_a_noop() {
    let t = Tmp::new("s-remove-scalar");
    let mut st = Store::load_in(t.path());
    st.set("a", &json!(1));
    st.remove("a.b.c");
    assert_eq!(st.get("a"), Some(json!(1)));
}

#[test]
fn typed_getters_fall_back_on_missing_or_wrong_type() {
    let t = Tmp::new("s-typed");
    let mut st = Store::load_in(t.path());
    st.set("n", &json!(2.5));
    st.set("i", &json!(7));
    st.set("b", &json!(true));
    st.set("s", &json!("text"));
    assert_eq!(st.get_f64("n", 0.0), 2.5);
    assert_eq!(st.get_f64("i", 0.0), 7.0, "an integer reads as a float");
    assert_eq!(st.get_f64("s", 9.0), 9.0);
    assert_eq!(st.get_f64("missing", 3.0), 3.0);
    assert!(st.get_bool("b", false));
    assert!(st.get_bool("s", true), "wrong type = fallback");
    assert!(!st.get_bool("missing", false));
    assert_eq!(st.get_str("s", "d"), "text");
    assert_eq!(st.get_str("n", "d"), "d");
    assert_eq!(st.get_str("missing", "d"), "d");
}

#[test]
fn keys_with_odd_shapes_do_not_panic() {
    let t = Tmp::new("s-odd");
    let mut st = Store::load_in(t.path());
    for k in ["", ".", "a.", ".a", "a..b", "ünï.ключ", "with space.x", "a-b.c_d"] {
        st.set(k, &json!(1));
        let _ = st.get(k);
        st.remove(k);
    }
}

// ---- save / load ----

#[test]
fn save_and_load_round_trip() {
    let t = Tmp::new("s-roundtrip");
    let mut st = Store::load_in(t.path());
    st.set("a.int", &json!(42));
    st.set("a.neg", &json!(-7));
    st.set("a.float", &json!(0.25));
    st.set("a.bool", &json!(false));
    st.set("a.str", &json!("say \"hi\"\nnext\tline \\ ü"));
    st.set("a.arr", &json!(["x", "y"]));
    st.set("b.c.d", &json!("deep"));
    st.save().unwrap();
    let back = Store::load_in(t.path());
    for k in ["a.int", "a.neg", "a.float", "a.bool", "a.str", "a.arr", "b.c.d"] {
        assert_eq!(back.get(k), st.get(k), "{k}");
    }
}

#[test]
fn save_writes_the_active_profile_file_privately() {
    let t = Tmp::new("s-perm");
    let mut st = Store::load_in(t.path());
    st.set("proxy.password", &json!("secret"));
    st.save().unwrap();
    let f = t.join("profiles/default/config.toml");
    assert_eq!(st.path, f);
    assert!(f.is_file());
    assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600, "may hold a password");
}

#[test]
fn save_leaves_no_temp_files() {
    let t = Tmp::new("s-tmp");
    let mut st = Store::load_in(t.path());
    st.set("x", &json!(1));
    for i in 0..5 {
        st.set("x", &json!(i));
        st.save().unwrap();
    }
    let names: Vec<String> = std::fs::read_dir(t.join("profiles/default")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["config.toml"]);
}

#[test]
fn an_empty_store_saves_and_loads() {
    let t = Tmp::new("s-empty");
    let st = Store::load_in(t.path());
    st.save().unwrap();
    assert_eq!(std::fs::read_to_string(t.join("profiles/default/config.toml")).unwrap().trim(), "");
    let again = Store::load_in(t.path());
    assert_eq!(again.get("anything"), None);
    assert!(!t.join("profiles/default/config.toml.bad").exists());
}

#[test]
fn save_removed_keys_are_gone_on_disk() {
    let t = Tmp::new("s-gone");
    let mut st = Store::load_in(t.path());
    st.set("a.b", &json!(1));
    st.set("c", &json!(2));
    st.save().unwrap();
    st.remove("a.b");
    st.save().unwrap();
    let text = std::fs::read_to_string(&st.path).unwrap();
    assert!(!text.contains("a") || !text.contains("[a]"), "{text}");
    let back = Store::load_in(t.path());
    assert_eq!(back.get("a.b"), None);
    assert_eq!(back.get("c"), Some(json!(2)));
}

#[test]
fn load_reads_a_hand_written_file() {
    let t = Tmp::new("s-hand");
    t.write("profiles/default/config.toml", "top = 1\n[wm]\nresize_grab = 8\n[wm.sub]\nflag = true\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get("top"), Some(json!(1)));
    assert_eq!(st.get("wm.resize_grab"), Some(json!(8)));
    assert_eq!(st.get("wm.sub.flag"), Some(json!(true)));
}

#[test]
fn a_broken_profile_is_kept_aside_and_store_starts_empty() {
    let t = Tmp::new("s-bad");
    t.write("profiles/default/config.toml", "a = [");
    let mut st = Store::load_in(t.path());
    assert_eq!(st.get("a"), None);
    assert_eq!(std::fs::read_to_string(t.join("profiles/default/config.toml.bad")).unwrap(), "a = [");
    assert!(!t.join("profiles/default/config.toml").exists());
    st.set("fresh", &json!(1));
    st.save().unwrap();
    assert_eq!(std::fs::read_to_string(t.join("profiles/default/config.toml.bad")).unwrap(), "a = [", "the broken copy is not overwritten");
}

#[test]
fn a_second_broken_file_does_not_replace_the_first_bad_copy() {
    let t = Tmp::new("s-bad2");
    t.write("profiles/default/config.toml", "first = [");
    let _ = Store::load_in(t.path());
    t.write("profiles/default/config.toml", "second = [");
    let _ = Store::load_in(t.path());
    assert_eq!(std::fs::read_to_string(t.join("profiles/default/config.toml.bad")).unwrap(), "first = [");
    let other: Vec<_> = std::fs::read_dir(t.join("profiles/default")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("config.toml.bad.")).collect();
    assert_eq!(other.len(), 1, "{other:?}");
    assert_eq!(std::fs::read_to_string(t.join("profiles/default").join(&other[0])).unwrap(), "second = [");
}

#[test]
fn a_broken_monitor_file_is_kept_aside_too() {
    let t = Tmp::new("s-bad-mon");
    let reg = registry(&t);
    t.write("profiles/default/monitors/DEL-1.toml", "= nope");
    let st = Store::load_in(t.path());
    assert!(st.monitor_ids().is_empty());
    assert_eq!(st.get_monitor(&reg, "DEL-1", "bar.size"), None);
    assert!(t.join("profiles/default/monitors/DEL-1.toml.bad").is_file());
}

#[test]
fn mtime_follows_the_files() {
    let t = Tmp::new("s-mtime");
    let st = Store::load_in(t.path());
    assert!(st.mtime().is_none(), "nothing on disk yet");
    st.save().unwrap();
    assert!(st.mtime().is_some());
}

// ---- migration ----

#[test]
fn old_config_is_moved_into_the_default_profile_once() {
    let t = Tmp::new("s-migrate");
    t.write("config.toml", "[bar]\nsize = 52\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get("bar.size"), Some(json!(52)));
    assert!(!t.join("config.toml").exists());
    assert!(t.join("profiles/default/config.toml").is_file());
}

#[test]
fn old_config_does_not_clobber_an_existing_profile() {
    let t = Tmp::new("s-migrate2");
    t.write("config.toml", "v = \"old\"\n");
    t.write("profiles/default/config.toml", "v = \"new\"\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get("v"), Some(json!("new")));
    assert!(t.join("config.toml").exists(), "left alone");
}

#[test]
fn old_config_is_not_used_by_other_profiles() {
    let t = Tmp::new("s-migrate3");
    t.write("config.toml", "v = 1\n");
    t.write("profile", "Work\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.profile, "Work");
    assert_eq!(st.get("v"), None);
}

// ---- moved keys ----

#[test]
fn moved_key_follows_the_table() {
    for (old, new) in MOVED {
        if let Some(prefix) = old.strip_suffix('.') {
            let _ = prefix;
            assert_eq!(moved_key(&format!("{old}x.y")), format!("{new}x.y"), "{old}");
        } else {
            assert_eq!(moved_key(old), *new, "{old}");
        }
    }
}

#[test]
fn moved_key_matches_whole_names_only() {
    assert_eq!(moved_key("docker.size"), "docker.size");
    assert_eq!(moved_key("dock"), "dock", "no dot: not under the prefix");
    assert_eq!(moved_key("shell.panel2"), "shell.panel2");
    assert_eq!(moved_key("shell.panel.x"), "shell.panel.x");
    assert_eq!(moved_key("wm.deco_style_x"), "wm.deco_style_x");
    assert_eq!(moved_key(""), "");
    assert_eq!(moved_key("launcher.width"), "launchers.kvarts.width");
    assert_eq!(moved_key("launchers.width"), "launchers.width");
}

#[test]
fn a_value_already_at_the_new_key_wins_over_the_old_one() {
    let t = Tmp::new("s-moved-wins");
    t.write("profiles/default/config.toml", "[dock]\nthickness = 1\n[panels.kvarts]\nthickness = 2\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get("panels.kvarts.thickness"), Some(json!(2)));
    assert_eq!(st.get("dock.thickness"), None, "the old key is dropped");
}

#[test]
fn moved_keys_are_written_back_under_the_new_name() {
    let t = Tmp::new("s-moved-save");
    t.write("profiles/default/config.toml", "[dock]\nthickness = 52\n");
    let st = Store::load_in(t.path());
    st.save().unwrap();
    let text = std::fs::read_to_string(&st.path).unwrap();
    assert!(!text.contains("[dock]"), "{text}");
    assert_eq!(Store::load_in(t.path()).get("panels.kvarts.thickness"), Some(json!(52)));
}

#[test]
fn moved_keys_apply_in_monitor_files_too() {
    let t = Tmp::new("s-moved-mon");
    let reg = registry(&t);
    t.write("profiles/default/monitors/conn-DP-1.toml", "[dock]\nposition = \"top\"\n[bar]\nsize = 9\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get_monitor(&reg, "conn-DP-1", "bar.size"), Some(json!(9)));
    assert_eq!(st.monitor_ids(), ["conn-DP-1"]);
}

#[test]
fn old_volume_keys_chain_to_the_panel_part() {
    // dock.* → panels.kvarts.* → panel-parts.*
    let t = Tmp::new("s-moved-chain");
    t.write("profiles/default/config.toml", "[dock]\nvolume_percent = true\nshow_player = false\nplayer_width = 300\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get("panel-parts.volume.percent"), Some(json!(true)));
    assert_eq!(st.get("panel-parts.player.show"), Some(json!(false)));
    assert_eq!(st.get("panel-parts.player.width"), Some(json!(300)));
    assert_eq!(st.get("panels.kvarts.volume_percent"), None);
}

/// BUG: `moved_key` applies only the first matching rule, but loading a profile chains the rules
/// (`dock.volume_percent` ends at `panel-parts.volume.percent`). A global theme that still uses the
/// old name therefore sets a key nobody reads.
#[test]
fn moved_key_chains_like_the_profile_loader() {
    assert_eq!(moved_key("dock.volume_percent"), "panel-parts.volume.percent");
}

// ---- profiles ----

#[test]
fn profile_names() {
    for ok in ["default", "Games", "My Profile", "a-b_c", "ünï", "профиль 2", "1", &"x".repeat(64)] {
        assert!(valid_profile(ok), "{ok:?}");
    }
    for bad in ["", ".hidden", "..", "a/b", "a\\b", "a.b", "a:b", "a\nb", "tab\t", &"x".repeat(65), "x*", "a\0b"] {
        assert!(!valid_profile(bad), "{bad:?}");
    }
}

#[test]
fn default_profile_is_always_listed() {
    let t = Tmp::new("p-list");
    assert_eq!(profiles(t.path()), ["default"]);
    std::fs::create_dir_all(t.join("profiles/Work")).unwrap();
    std::fs::create_dir_all(t.join("profiles/.hidden")).unwrap();
    std::fs::create_dir_all(t.join("profiles/bad.name")).unwrap();
    t.write("profiles/afile", "x");
    assert_eq!(profiles(t.path()), ["Work", "default"], "sorted; invalid names and plain files left out");
}

#[test]
fn active_profile_reads_and_trims() {
    let t = Tmp::new("p-active");
    assert_eq!(active_profile(t.path()), "default");
    t.write("profile", "  Work  \n\n");
    assert_eq!(active_profile(t.path()), "Work");
    t.write("profile", "");
    assert_eq!(active_profile(t.path()), "default");
    t.write("profile", "../evil");
    assert_eq!(active_profile(t.path()), "default");
}

#[test]
fn switching_creates_an_empty_profile() {
    let t = Tmp::new("p-switch");
    switch_profile(t.path(), "Work", None).unwrap();
    assert_eq!(active_profile(t.path()), "Work");
    assert!(t.join("profiles/Work").is_dir());
    assert_eq!(std::fs::read_to_string(t.join("profile")).unwrap(), "Work\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.profile, "Work");
    assert!(st.path.ends_with("profiles/Work/config.toml"));
}

#[test]
fn switching_to_an_existing_profile_keeps_its_content_and_ignores_copy_from() {
    let t = Tmp::new("p-switch-exist");
    t.write("profiles/A/config.toml", "v = \"a\"\n");
    t.write("profiles/B/config.toml", "v = \"b\"\n");
    switch_profile(t.path(), "A", Some("B")).unwrap();
    assert_eq!(Store::load_in(t.path()).get("v"), Some(json!("a")));
}

#[test]
fn copying_a_profile_copies_monitors_too() {
    let t = Tmp::new("p-copy");
    t.write("profiles/default/config.toml", "v = 1\n");
    t.write("profiles/default/monitors/DEL-1.toml", "[bar]\nsize = 3\n");
    switch_profile(t.path(), "Copy", Some("default")).unwrap();
    assert!(t.join("profiles/Copy/monitors/DEL-1.toml").is_file());
    assert_eq!(Store::load_in(t.path()).get("v"), Some(json!(1)));
    // the copy is independent
    let mut st = Store::load_in(t.path());
    st.set("v", &json!(2));
    st.save().unwrap();
    switch_profile(t.path(), "default", None).unwrap();
    assert_eq!(Store::load_in(t.path()).get("v"), Some(json!(1)));
}

#[test]
fn copy_from_a_missing_or_bad_profile_makes_an_empty_one() {
    let t = Tmp::new("p-copy-bad");
    switch_profile(t.path(), "A", Some("ghost")).unwrap();
    switch_profile(t.path(), "B", Some("../x")).unwrap();
    assert!(t.join("profiles/A").is_dir() && t.join("profiles/B").is_dir());
    assert_eq!(std::fs::read_dir(t.join("profiles/B")).unwrap().count(), 0);
}

#[test]
fn bad_profile_names_are_refused_and_change_nothing() {
    let t = Tmp::new("p-bad");
    for bad in ["", "../evil", "a/b", ".x", "a.b"] {
        assert!(switch_profile(t.path(), bad, None).is_err(), "{bad:?}");
    }
    assert!(!t.join("profile").exists());
    assert!(!t.join("profiles").exists());
}

#[test]
fn deleting_profiles() {
    let t = Tmp::new("p-delete");
    switch_profile(t.path(), "Work", None).unwrap();
    switch_profile(t.path(), "Games", None).unwrap();
    assert!(delete_profile(t.path(), "Games").is_err(), "the active one stays");
    assert!(delete_profile(t.path(), "default").is_err());
    assert!(delete_profile(t.path(), "../x").is_err());
    assert!(delete_profile(t.path(), "").is_err());
    delete_profile(t.path(), "Work").unwrap();
    assert!(!t.join("profiles/Work").exists());
    delete_profile(t.path(), "NeverExisted").unwrap();
    assert_eq!(profiles(t.path()), ["Games", "default"]);
}

#[test]
fn deleting_a_profile_removes_its_monitor_files() {
    let t = Tmp::new("p-delete-mon");
    t.write("profiles/Old/config.toml", "a = 1\n");
    t.write("profiles/Old/monitors/X.toml", "a = 1\n");
    delete_profile(t.path(), "Old").unwrap();
    assert!(!t.join("profiles/Old").exists());
}

#[test]
fn profiles_do_not_share_values() {
    let t = Tmp::new("p-isolated");
    let mut a = Store::load_in(t.path());
    a.set("v", &json!("default-value"));
    a.save().unwrap();
    switch_profile(t.path(), "Other", None).unwrap();
    let mut b = Store::load_in(t.path());
    assert_eq!(b.get("v"), None);
    b.set("v", &json!("other-value"));
    b.save().unwrap();
    switch_profile(t.path(), "default", None).unwrap();
    assert_eq!(Store::load_in(t.path()).get("v"), Some(json!("default-value")));
}

// ---- layers ----

#[test]
fn get_or_default_uses_the_schema() {
    let t = Tmp::new("l-default");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    assert_eq!(st.get_or_default(&reg, "bar.size"), Some(json!(40)));
    assert_eq!(st.get_or_default(&reg, "general.clock"), Some(json!(false)));
    assert_eq!(st.get_or_default(&reg, "general.mode"), Some(json!("a")), "first choice");
    assert_eq!(st.get_or_default(&reg, "general.name"), Some(json!("anon")));
    assert_eq!(st.get_or_default(&reg, "bar.nested.deep"), Some(json!(5.0)), "slider: its minimum");
    assert_eq!(st.get_or_default(&reg, "no.such"), None);
    st.set("bar.size", &json!(10));
    assert_eq!(st.get_or_default(&reg, "bar.size"), Some(json!(10)));
}

#[test]
fn effective_is_stored_then_theme_then_schema() {
    let t = Tmp::new("l-effective");
    let reg = registry(&t);
    let th = themes(&t, &[("t1.toml", "[theme]\nid = \"t1\"\n[settings.bar]\nsize = 60\n[settings.general]\nname = \"themed\"\n")]);
    let mut st = Store::load_in(t.path());
    // default theme has nothing to say: schema
    assert_eq!(st.effective(&reg, &th, "bar.size"), Some(json!(40)));
    st.set("theme.name", &json!("t1"));
    assert_eq!(th.chosen(&|k| st.get(k)), "t1");
    assert_eq!(st.effective(&reg, &th, "bar.size"), Some(json!(60)), "theme beats schema");
    assert_eq!(st.effective(&reg, &th, "general.name"), Some(json!("themed")));
    assert_eq!(st.effective(&reg, &th, "general.clock"), Some(json!(false)), "untouched: schema");
    st.set("bar.size", &json!(33));
    assert_eq!(st.effective(&reg, &th, "bar.size"), Some(json!(33)), "stored beats theme");
    st.remove("bar.size");
    assert_eq!(st.effective(&reg, &th, "bar.size"), Some(json!(60)), "forgetting a value brings the theme back");
}

#[test]
fn theme_id_defaults_and_survives_a_non_string() {
    let t = Tmp::new("l-themeid");
    let th = themes(&t, &[]);
    let mut st = Store::load_in(t.path());
    assert_eq!(th.chosen(&|k| st.get(k)), "kvarts");
    st.set("theme.name", &json!(5));
    assert_eq!(th.chosen(&|k| st.get(k)), "kvarts");
}

/// schema → rice `kvarts` → theme → chosen rice → the user
#[test]
fn a_rice_lies_between_the_theme_and_the_user() {
    let t = Tmp::new("l-rice");
    let reg = registry(&t);
    let rice = |id: &str, more: &str| {
        let d = t.join("rices").join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("kvarts.toml"), "kind = \"rice\"\n").unwrap();
        std::fs::write(d.join("settings.toml"), more).unwrap();
        d
    };
    rice("kvarts", "[bar]\nsize = 10\n[look]\nicons = \"base\"\ncursor = \"base\"");
    let glass = rice("glass", "[look]\nicons = \"glass\"");
    std::fs::write(glass.join("theme.toml"), "[theme]\nextends = \"night\"\n[colors]\naccent = \"#00aaff\"").unwrap();
    themes(&t, &[("night.toml", "[theme]\nid = \"night\"\n[colors]\naccent = \"#ff0000\"\npaper = \"#000011\"\n[settings.look]\nicons = \"night\"\ncursor = \"night\"")]);
    let rices = kvarts_config::Rices::load_from(&[(t.join("rices"), true)], &kvarts_config::Slots::builtin());
    let th = Themes::load_with(&[t.join("themes")], rices);
    let mut st = Store::load_in(t.path());
    let shown = |st: &Store, k: &str| st.effective(&reg, &th, k).unwrap_or_default();
    assert_eq!((shown(&st, "bar.size"), shown(&st, "look.icons")), (json!(10), json!("base")), "nothing chosen: the rice kvarts");
    st.set("theme.name", &json!("night"));
    assert_eq!((shown(&st, "bar.size"), shown(&st, "look.icons")), (json!(10), json!("night")), "a theme alone lies above the rice kvarts");
    st.set("rice.name", &json!("glass"));
    assert_eq!((shown(&st, "look.icons"), shown(&st, "look.cursor")), (json!("glass"), json!("night")));
    assert_eq!(th.resolve(&st).color("accent"), "#ff0000", "a theme chosen by itself gives the colours");
    st.remove("theme.name");
    let r = th.resolve(&st);
    assert_eq!((r.color("accent"), r.color("paper")), ("#00aaff", "#000011"), "else they come from the rice");
    assert_eq!(st.merged_json_with(&reg, Some(&th))["look"]["icons"], "glass");
    st.set("look.icons", &json!("mine"));
    assert_eq!(shown(&st, "look.icons"), json!("mine"));
    st.set("rice.name", &json!("gone"));
    assert_eq!(shown(&st, "look.cursor"), json!("base"), "a rice that is not installed: kvarts");
}

#[test]
fn an_unknown_theme_name_falls_back_to_the_default_theme() {
    let t = Tmp::new("l-unknown-theme");
    let reg = registry(&t);
    let th = themes(&t, &[("kvarts.toml", "[theme]\nid = \"kvarts\"\n[settings.bar]\nsize = 11\n")]);
    let mut st = Store::load_in(t.path());
    st.set("theme.name", &json!("ghost"));
    assert_eq!(st.effective(&reg, &th, "bar.size"), Some(json!(11)));
}

#[test]
fn monitor_values_are_per_monitor_keys_only() {
    let t = Tmp::new("m-layer");
    let reg = registry(&t);
    let th = themes(&t, &[]);
    let mut st = Store::load_in(t.path());
    st.set("bar.size", &json!(44));
    st.set_monitor(&reg, "ACI-1", "bar.size", &json!(60)).unwrap();
    assert_eq!(st.get_monitor(&reg, "ACI-1", "bar.size"), Some(json!(60)));
    assert_eq!(st.get_monitor(&reg, "other", "bar.size"), None);
    assert_eq!(st.effective_on(&reg, &th, "ACI-1", "bar.size"), Some(json!(60)));
    assert_eq!(st.effective_on(&reg, &th, "other", "bar.size"), Some(json!(44)));
    assert_eq!(st.get("bar.size"), Some(json!(44)), "the profile value is untouched");
    // nested per-monitor key
    st.set_monitor(&reg, "ACI-1", "bar.nested.deep", &json!(20)).unwrap();
    assert_eq!(st.get_monitor(&reg, "ACI-1", "bar.nested.deep"), Some(json!(20)));
}

#[test]
fn global_and_unknown_keys_cannot_be_set_per_monitor() {
    let t = Tmp::new("m-refuse");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    assert!(st.set_monitor(&reg, "M", "bar.pinned", &json!(true)).is_err(), "explicit scope = global in a monitor section");
    assert!(st.set_monitor(&reg, "M", "general.clock", &json!(true)).is_err());
    assert!(st.set_monitor(&reg, "M", "no.such.key", &json!(1)).is_err());
    assert!(st.monitor_ids().is_empty());
}

#[test]
fn bad_monitor_ids_are_refused() {
    let t = Tmp::new("m-badid");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    for bad in ["", "../x", "a/b", ".hidden", "/abs"] {
        assert!(st.set_monitor(&reg, bad, "bar.size", &json!(1)).is_err(), "{bad:?}");
    }
    assert!(st.monitor_ids().is_empty());
    for ok in ["ACI-VG27AQ-1", "conn-DP-1", "a b", "ünï"] {
        st.set_monitor(&reg, ok, "bar.size", &json!(1)).unwrap();
    }
}

#[test]
fn monitor_files_round_trip_and_the_emptied_one_is_deleted() {
    let t = Tmp::new("m-files");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    st.set_monitor(&reg, "A-1", "bar.size", &json!(1)).unwrap();
    st.set_monitor(&reg, "B-2", "bar.size", &json!(2)).unwrap();
    st.save().unwrap();
    let f = t.join("profiles/default/monitors/A-1.toml");
    assert!(f.is_file());
    assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);

    let mut st = Store::load_in(t.path());
    assert_eq!(st.monitor_ids(), ["A-1", "B-2"]);
    assert_eq!(st.monitor_overrides(&reg, "bar.size"), [("A-1".to_string(), json!(1)), ("B-2".to_string(), json!(2))]);
    st.remove_monitor("A-1", "bar.size");
    assert_eq!(st.monitor_ids(), ["B-2"], "an empty monitor is not listed");
    st.save().unwrap();
    assert!(!f.exists());
    assert!(t.join("profiles/default/monitors/B-2.toml").is_file());
    // removing from an unknown monitor is harmless
    st.remove_monitor("ghost", "bar.size");
}

#[test]
fn a_monitor_file_value_of_a_global_key_is_ignored() {
    let t = Tmp::new("m-ignore");
    let reg = registry(&t);
    t.write("profiles/default/monitors/M.toml", "[general]\nclock = true\n[bar]\nsize = 5\n");
    let st = Store::load_in(t.path());
    assert_eq!(st.get_monitor(&reg, "M", "general.clock"), None);
    assert_eq!(st.get_monitor(&reg, "M", "bar.size"), Some(json!(5)));
}

#[test]
fn non_toml_files_in_the_monitors_folder_are_ignored() {
    let t = Tmp::new("m-nontoml");
    t.write("profiles/default/monitors/M.toml", "[bar]\nsize = 5\n");
    t.write("profiles/default/monitors/notes.txt", "hello");
    t.write("profiles/default/monitors/M.toml.bad", "x");
    let st = Store::load_in(t.path());
    assert_eq!(st.monitor_ids(), ["M"]);
}

#[test]
fn monitors_follow_the_active_profile() {
    let t = Tmp::new("m-profile");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    st.set_monitor(&reg, "M", "bar.size", &json!(1)).unwrap();
    st.save().unwrap();
    switch_profile(t.path(), "Other", None).unwrap();
    assert!(Store::load_in(t.path()).monitor_ids().is_empty());
}

// ---- merged / published json ----

#[test]
fn merged_json_overlays_defaults_theme_and_stored() {
    let t = Tmp::new("j-merged");
    let reg = registry(&t);
    let th = themes(&t, &[("t1.toml", "[theme]\nid = \"t1\"\n[settings.bar]\nsize = 60\n[settings.general]\nname = \"themed\"\n")]);
    let mut st = Store::load_in(t.path());
    let v = st.merged_json(&reg);
    assert_eq!(v["bar"]["size"], json!(40));
    assert_eq!(v["bar"]["pinned"], json!(false));
    assert_eq!(v["bar"]["nested"]["deep"], json!(5.0));
    assert_eq!(v["general"]["name"], json!("anon"));
    st.set("theme.name", &json!("t1"));
    st.set("general.clock", &json!(true));
    st.set("unrelated.extra", &json!("kept"));
    let v = st.merged_json_with(&reg, Some(&th));
    assert_eq!(v["bar"]["size"], json!(60), "theme");
    assert_eq!(v["general"]["name"], json!("themed"));
    assert_eq!(v["general"]["clock"], json!(true), "stored");
    assert_eq!(v["unrelated"]["extra"], json!("kept"), "keys the schema does not know survive");
    // without themes the theme layer is skipped
    assert_eq!(st.merged_json(&reg)["bar"]["size"], json!(40));
}

#[test]
fn merged_json_stored_table_merges_into_default_table() {
    let t = Tmp::new("j-merge-tables");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    st.set("bar.size", &json!(1));
    let v = st.merged_json(&reg);
    assert_eq!(v["bar"]["size"], json!(1));
    assert_eq!(v["bar"]["pinned"], json!(false), "siblings keep their defaults");
}

#[test]
fn stored_scalar_replaces_a_default_table_in_merged_json() {
    let t = Tmp::new("j-scalar-over-table");
    let reg = registry(&t);
    let mut st = Store::load_in(t.path());
    st.set("bar", &json!("flat"));
    assert_eq!(st.merged_json(&reg)["bar"], json!("flat"));
}

#[test]
fn effective_json_publishes_the_documented_keys() {
    let t = Tmp::new("j-effective");
    let reg = registry(&t);
    let th = themes(&t, &[]);
    switch_profile(t.path(), "Work", None).unwrap();
    switch_profile(t.path(), "default", None).unwrap();
    let st = Store::load_in(t.path());
    let v = st.effective_json(&reg, &th, &[]);
    for k in ["theme", "pkg", "slots", "shell", "parts", "widgets", "profile", "profiles", "screens", "bar", "general"] {
        assert!(!v[k].is_null(), "missing {k}");
    }
    assert_eq!(v["profile"], json!("default"));
    assert_eq!(v["profiles"], json!(["Work", "default"]));
    assert_eq!(v["theme"]["name"], json!("kvarts"));
    assert!(v["theme"]["colors"]["ink"].is_string());
    assert!(v["shell"]["slots"].is_array());
    assert_eq!(v["screens"], json!({}));
}

#[test]
fn effective_json_lists_connected_monitors_with_their_own_values() {
    let t = Tmp::new("j-screens");
    let reg = registry(&t);
    let th = themes(&t, &[]);
    let mut st = Store::load_in(t.path());
    st.set_monitor(&reg, "ACI-1", "bar.size", &json!(60)).unwrap();
    st.set_monitor(&reg, "gone-9", "bar.size", &json!(70)).unwrap();
    let mons = vec![
        Monitor { connector: "DP-1".into(), id: "ACI-1".into(), title: "ACI".into() },
        Monitor { connector: "DP-2".into(), id: "DEL-2".into(), title: "DEL".into() },
    ];
    let v = st.effective_json(&reg, &th, &mons);
    let s = v["screens"].as_object().unwrap();
    assert_eq!(s.len(), 2, "a monitor that is gone and not a conn- id is not published: {s:?}");
    assert_eq!(s["DP-1"]["monitor"], json!("ACI-1"));
    assert_eq!(s["DP-1"]["values"]["bar"]["size"], json!(60));
    assert_eq!(s["DP-2"]["monitor"], json!("DEL-2"));
    assert!(s["DP-2"]["values"]["bar"].is_null());
    for conn in ["DP-1", "DP-2"] {
        assert!(s[conn]["values"]["pkg"].is_object() && s[conn]["values"]["slots"].is_object(), "{conn}");
    }
    assert_eq!(v["bar"]["size"], json!(40), "the global value is not touched by monitors");
}

#[test]
fn effective_json_connector_only_monitors_are_published_once() {
    let t = Tmp::new("j-conn");
    let reg = registry(&t);
    let th = themes(&t, &[]);
    let mut st = Store::load_in(t.path());
    st.set_monitor(&reg, "conn-Virtual-1", "bar.size", &json!(30)).unwrap();
    // not connected: still published by its connector
    let v = st.effective_json(&reg, &th, &[]);
    assert_eq!(v["screens"]["Virtual-1"]["values"]["bar"]["size"], json!(30));
    assert_eq!(v["screens"]["Virtual-1"]["monitor"], json!("conn-Virtual-1"));
    // connected under that same connector: no duplicate
    let mons = vec![Monitor { connector: "Virtual-1".into(), id: "conn-Virtual-1".into(), title: "Virtual-1".into() }];
    let v = st.effective_json(&reg, &th, &mons);
    assert_eq!(v["screens"].as_object().unwrap().len(), 1);
}

#[test]
fn per_monitor_slot_choice_is_resolved_for_that_screen() {
    let t = Tmp::new("j-slot-screen");
    let reg = registry(&t);
    let th = themes(&t, &[]);
    let mut st = Store::load_in(t.path());
    st.set("slot.panel", &json!("does-not-exist-anywhere"));
    // slot.panel is a per-monitor setting in the real schema; here the test registry has no such field,
    // so the screen's own values stay empty and only the global choice is resolved
    let mons = vec![Monitor { connector: "DP-1".into(), id: "A".into(), title: "A".into() }];
    let v = st.effective_json(&reg, &th, &mons);
    assert_eq!(v["slots"]["panel"]["fallback_from"], json!("does-not-exist-anywhere"));
    assert!(v["slots"]["panel"]["reason"].as_str().is_some_and(|r| !r.is_empty()));
    assert_eq!(v["screens"]["DP-1"]["values"]["slots"]["panel"]["fallback_from"], json!("does-not-exist-anywhere"));
}

#[test]
fn config_dir_prefers_the_explicit_folder_in_a_load_in() {
    // Store::load_in never consults the environment: it works in the folder it is given
    let t = Tmp::new("c-dir");
    let st = Store::load_in(t.path());
    assert_eq!(st.dir, t.path());
}
