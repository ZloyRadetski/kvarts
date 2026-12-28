//! slots.toml: parsing, lookups, and choosing a package for a slot.
mod common;
use common::Tmp;
use kvarts_config::slots::*;
use serde_json::json;
use std::path::PathBuf;

const TWO: &str = r#"
[[slot]]
id = "panel"
kind = "panels"
file = "Main.qml"
default = "kvarts"
scope = "monitor"
instances = "monitor"
process = true
place = "window"
closable = true
animations = ["menu", "popup"]

[[slot]]
id = "launcher"
kind = "launchers"
file = "Launcher.qml"
default = "kvarts"
popup = "launcher"
process = true
place = "pointer"
key = "slot.launcher.choice"
publish = "pkg.launch"

[[slot]]
id = "widget"
kind = "widgets"
file = "Main.qml"
instances = "many"
resolve = false

[[slot]]
id = "fx"
kind = "animations"
file = "Anim.qml"
instances = "event"
process = true
"#;

fn slots() -> Slots {
    Slots::parse(TWO).unwrap()
}

#[test]
fn defaults_of_a_minimal_slot() {
    let s = Slots::parse("[[slot]]\nid = \"a\"\nkind = \"k\"\nfile = \"f.qml\"\n").unwrap();
    let a = s.get("a").unwrap();
    assert_eq!(a.default, "");
    assert_eq!(a.instances, Instances::One);
    assert_eq!(a.place, Place::First);
    assert!(a.resolve && !a.process && !a.closable && !a.per_monitor());
    assert!(a.popup.is_none() && a.scope.is_none() && a.animations.is_empty());
    assert_eq!(a.key(), "slot.a", "the choice is stored under slot.<id>");
}

#[test]
fn all_fields_are_read() {
    let p = slots();
    let panel = p.get("panel").unwrap();
    assert_eq!((panel.kind.as_str(), panel.file.as_str(), panel.default.as_str()), ("panels", "Main.qml", "kvarts"));
    assert_eq!(panel.instances, Instances::Monitor);
    assert!(panel.per_monitor() && panel.process && panel.closable);
    assert_eq!(panel.place, Place::Window);
    assert_eq!(panel.animations, ["menu", "popup"]);
    let l = p.get("launcher").unwrap();
    assert_eq!(l.key(), "slot.launcher.choice");
    assert_eq!(l.place, Place::Pointer);
    assert_eq!(l.popup.as_deref(), Some("launcher"));
}

#[test]
fn parse_errors() {
    assert!(Slots::parse("[[slot]]\nid = \"a\"\n").is_err(), "kind and file are required");
    assert!(Slots::parse("[[slot]]\nkind = \"k\"\nfile = \"f\"\n").is_err(), "an id is required");
    assert!(Slots::parse("[[slot]]\nid=\"a\"\nkind=\"k\"\nfile=\"f\"\ninstances = \"lots\"\n").is_err());
    assert!(Slots::parse("[[slot]]\nid=\"a\"\nkind=\"k\"\nfile=\"f\"\nplace = \"moon\"\n").is_err());
    assert!(Slots::parse("not toml [").is_err());
    assert!(Slots::parse("").unwrap().list.is_empty());
    assert!(Slots::parse("# only a comment").unwrap().list.is_empty());
}

#[test]
fn place_names() {
    assert_eq!(Place::Pointer.as_str(), "pointer");
    assert_eq!(Place::First.as_str(), "first");
    assert_eq!(Place::Window.as_str(), "window");
    assert_eq!(Place::default(), Place::First);
}

#[test]
fn lookups() {
    let s = slots();
    assert!(s.get("panel").is_some() && s.get("nope").is_none() && s.get("").is_none());
    assert_eq!(s.by_popup("launcher").unwrap().id, "launcher");
    assert!(s.by_popup("panel").is_none());
    assert_eq!(s.popups(), ["launcher"]);
    assert_eq!(s.by_kind("widgets").unwrap().id, "widget");
    assert!(s.by_kind("nothing").is_none());
    assert_eq!(s.processes(), ["panel", "launcher", "fx"]);
}

#[test]
fn host_table_lists_only_one_instance_process_slots() {
    let t = slots().host_table();
    let a = t.as_array().unwrap();
    // panel is per monitor, fx is per event, widget is no process: only the launcher remains
    assert_eq!(a.len(), 1);
    assert_eq!(a[0], json!({ "id": "launcher", "kind": "launchers", "default": "kvarts", "place": "pointer", "closable": false, "popup": "launcher" }));
    assert_eq!(Slots::default().host_table(), json!([]));
}

#[test]
fn builtin_table_is_consistent() {
    let s = Slots::builtin();
    assert!(!s.list.is_empty());
    let mut ids: Vec<_> = s.list.iter().map(|x| x.id.as_str()).collect();
    ids.sort();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "slot ids are unique");
    let mut popups = s.popups();
    popups.sort();
    popups.dedup();
    assert_eq!(popups.len(), s.popups().len(), "popup names are unique");
    for x in &s.list {
        assert!(!x.kind.is_empty() && !x.file.is_empty(), "{}", x.id);
        if x.instances == Instances::Event {
            assert!(x.key().contains("{event}"), "{}: an event slot's key names the event", x.id);
        }
        if x.instances == Instances::One || x.instances == Instances::Monitor {
            assert!(!x.default.is_empty() || !x.resolve, "{}: a chosen slot needs a default", x.id);
        }
    }
    // every host-table entry is a process slot
    for e in s.host_table().as_array().unwrap() {
        assert!(s.processes().contains(&e["id"].as_str().unwrap().to_string()));
    }
}

// ---- Resolved ----

#[test]
fn resolved_url_and_json() {
    let none = Resolved::default();
    assert_eq!(none.url(), "");
    assert_eq!(none.json(), json!({ "package": "", "file": "", "fallback_from": "", "reason": "", "disabled": false, "turns_light": false }));
    let r = Resolved { package: "p".into(), file: Some(PathBuf::from("/x/y/Main.qml")), fallback_from: "q".into(), reason: "why".into(), disabled: true, turns_light: true };
    assert_eq!(r.url(), "file:///x/y/Main.qml");
    assert_eq!(r.json(), json!({ "package": "p", "file": "file:///x/y/Main.qml", "fallback_from": "q", "reason": "why", "disabled": true, "turns_light": true }));
}

// ---- resolve_in ----

fn pkg(root: &Tmp, rel: &str, manifest: &str, files: &[&str]) {
    root.write(&format!("{rel}/kvarts.toml"), manifest);
    for f in files {
        root.write(&format!("{rel}/{f}"), "Item {}");
    }
}

fn panel() -> Slots {
    Slots::parse("[[slot]]\nid = \"panel\"\nkind = \"panels\"\nfile = \"Main.qml\"\ndefault = \"kvarts\"\n").unwrap()
}

fn go(roots: &[&Tmp], id: &str) -> Resolved {
    let s = panel();
    let roots: Vec<PathBuf> = roots.iter().map(|t| t.path().to_path_buf()).collect();
    resolve_in(&roots, s.get("panel").unwrap(), id, "en")
}

#[test]
fn a_runnable_package_is_chosen() {
    let t = Tmp::new("sl-ok");
    pkg(&t, "kvarts", "slot = \"panel\"\n", &["Main.qml"]);
    pkg(&t, "mine", "slot = \"panel\"\n", &["Main.qml"]);
    let r = go(&[&t], "mine");
    assert_eq!(r.package, "mine");
    assert_eq!(r.file, Some(t.join("mine/Main.qml")));
    assert!(r.fallback_from.is_empty() && r.reason.is_empty() && !r.disabled);
}

#[test]
fn an_empty_choice_is_the_default() {
    let t = Tmp::new("sl-empty");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    let r = go(&[&t], "");
    assert_eq!(r.package, "kvarts");
    assert!(r.fallback_from.is_empty(), "choosing nothing is not a fallback");
}

#[test]
fn a_missing_package_falls_back_to_the_default() {
    let t = Tmp::new("sl-missing");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    let r = go(&[&t], "ghost");
    assert_eq!((r.package.as_str(), r.fallback_from.as_str()), ("kvarts", "ghost"));
    assert_eq!(r.reason, "is not installed");
    assert!(r.file.is_some());
}

#[test]
fn problems_are_explained() {
    let t = Tmp::new("sl-problems");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    pkg(&t, "nofile", "", &[]);
    pkg(&t, "wrong", "slot = \"launcher\"\n", &["Main.qml"]);
    pkg(&t, "future", "api = 99\n", &["Main.qml"]);
    pkg(&t, "broken", "this is = = not toml", &["Main.qml"]);
    let reason = |id: &str| {
        let r = go(&[&t], id);
        assert_eq!(r.package, "kvarts", "{id} falls back");
        assert_eq!(r.fallback_from, id);
        r.reason
    };
    assert_eq!(reason("nofile"), "has no Main.qml");
    assert!(reason("wrong").contains("launcher"));
    assert!(!reason("future").is_empty());
    assert!(!reason("broken").is_empty());
}

#[test]
fn bad_ids_are_refused_before_touching_the_disk() {
    let t = Tmp::new("sl-badid");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    t.write("secret/Main.qml", "x");
    for id in [".", "..", "../secret", "a/b", "/etc", "a\\b"] {
        let r = go(&[&t], id);
        assert_eq!(r.package, "kvarts", "{id:?}");
        assert_eq!(r.fallback_from, id);
        assert!(r.reason.contains("bad package id"), "{id:?}: {}", r.reason);
        assert_ne!(r.file, Some(t.join("secret/Main.qml")));
    }
}

#[test]
fn the_default_missing_gives_nothing() {
    let t = Tmp::new("sl-nodefault");
    let r = go(&[&t], "");
    assert_eq!(r.package, "");
    assert!(r.file.is_none());
    assert_eq!(r.url(), "");
    assert_eq!(r.fallback_from, "kvarts");
    assert_eq!(r.reason, "is not installed");
    let r = go(&[&t], "other");
    assert_eq!((r.package.as_str(), r.fallback_from.as_str()), ("", "other"));
    assert!(r.file.is_none());
}

#[test]
fn the_default_itself_broken_gives_nothing_and_says_why() {
    let t = Tmp::new("sl-brokendefault");
    pkg(&t, "kvarts", "", &[]);
    let r = go(&[&t], "kvarts");
    assert!(r.file.is_none() && r.package.is_empty());
    assert_eq!(r.reason, "has no Main.qml");
}

#[test]
fn the_first_root_wins_and_a_broken_copy_is_skipped() {
    let user = Tmp::new("sl-user");
    let sys = Tmp::new("sl-sys");
    pkg(&sys, "kvarts", "", &["Main.qml"]);
    pkg(&sys, "dup", "", &["Main.qml"]);
    pkg(&user, "dup", "", &["Main.qml"]);
    assert_eq!(go(&[&user, &sys], "dup").file, Some(user.join("dup/Main.qml")));
    assert_eq!(go(&[&sys, &user], "dup").file, Some(sys.join("dup/Main.qml")));
    // the user's copy has no file: the system one runs, no fallback
    let user2 = Tmp::new("sl-user2");
    pkg(&user2, "dup", "", &[]);
    let r = go(&[&user2, &sys], "dup");
    assert_eq!(r.file, Some(sys.join("dup/Main.qml")));
    assert!(r.fallback_from.is_empty());
}

#[test]
fn the_reason_comes_from_the_first_copy_that_failed() {
    let a = Tmp::new("sl-ra");
    let b = Tmp::new("sl-rb");
    pkg(&a, "kvarts", "", &["Main.qml"]);
    pkg(&a, "x", "", &[]);
    pkg(&b, "x", "api = 99\n", &["Main.qml"]);
    let r = go(&[&a, &b], "x");
    assert_eq!(r.reason, "has no Main.qml");
}

#[test]
fn a_folder_without_a_manifest_is_not_a_package() {
    let t = Tmp::new("sl-nomanifest");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    t.write("bare/Main.qml", "Item {}");
    let r = go(&[&t], "bare");
    assert_eq!((r.package.as_str(), r.fallback_from.as_str(), r.reason.as_str()), ("kvarts", "bare", "is not installed"));
}

#[test]
fn a_file_where_the_package_folder_should_be_is_ignored() {
    let t = Tmp::new("sl-file");
    pkg(&t, "kvarts", "", &["Main.qml"]);
    t.write("plain", "just a file");
    assert_eq!(go(&[&t], "plain").package, "kvarts");
}

#[test]
fn no_roots_at_all() {
    let r = go(&[], "x");
    assert!(r.file.is_none() && r.package.is_empty());
}

// ---- resolve_all ----

#[test]
fn resolve_all_skips_slots_that_are_not_resolved() {
    let s = Slots::parse("[[slot]]\nid = \"w\"\nkind = \"kvarts-test-none\"\nfile = \"f\"\ninstances = \"many\"\nresolve = false\n").unwrap();
    let (pkg, info, parts, widgets) = resolve_all(&s, &json!({}));
    assert_eq!((pkg, info, parts, widgets), (json!({}), json!({}), json!({}), json!({})));
    let (a, b, c, d) = resolve_all(&Slots::default(), &json!({}));
    assert!(a == json!({}) && b == json!({}) && c == json!({}) && d == json!({}));
}

#[test]
fn resolve_all_reports_a_missing_event_slot_as_empty() {
    let s = Slots::parse("[[slot]]\nid = \"e\"\nkind = \"kvarts-test-none\"\nfile = \"f\"\ninstances = \"event\"\nkey = \"anim.{event}\"\n").unwrap();
    let (_, info, _, _) = resolve_all(&s, &json!({}));
    assert_eq!(info["e"], json!({}));
    let (pkg, info, _, _) = resolve_all(&s, &json!({ "anim": { "menu": "ghost", "menu_ms": 120, "num": 5 } }));
    assert_eq!(info["e"].as_object().unwrap().keys().collect::<Vec<_>>(), ["menu"], "only string values without an underscore are events");
    assert_eq!(info["e"]["menu"]["fallback_from"], "ghost");
    assert_eq!(pkg["e"], "", "a missing package publishes an empty url");
}

#[test]
fn resolve_all_publishes_a_chosen_slot_under_its_publish_key() {
    let s = Slots::parse("[[slot]]\nid = \"one\"\nkind = \"kvarts-test-none\"\nfile = \"f\"\ndefault = \"d\"\npublish = \"pkg.shown\"\nkey = \"my.choice\"\n").unwrap();
    let (pkg, info, _, _) = resolve_all(&s, &json!({ "my": { "choice": "other" } }));
    assert_eq!(pkg, json!({ "shown": "" }));
    assert_eq!(info["one"]["fallback_from"], "other");
    assert_eq!(info["one"]["package"], "");
}

#[test]
fn a_panel_says_in_its_manifest_that_it_turns_light() {
    let root = Tmp::new("sl-turns");
    pkg(&root, "turns", "id = \"turns\"\nversion = \"1\"\napi = 1\nslot = \"panel\"\nname = \"T\"\nturns_light = true\n", &["Main.qml"]);
    pkg(&root, "stays", "id = \"stays\"\nversion = \"1\"\napi = 1\nslot = \"panel\"\nname = \"S\"\n", &["Main.qml"]);
    assert!(go(&[&root], "turns").turns_light);
    assert!(!go(&[&root], "stays").turns_light);
}
