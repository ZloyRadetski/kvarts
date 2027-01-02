//! The shipped data (settings/*.toml, themes/*.toml, slots.toml) must load and stay consistent.
use kvarts_config::schema::{Kind, Scope};
use kvarts_config::{Group, Page, Registry, Section, Themes};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Deserialize, Default)]
struct Manifest {
    #[serde(default)]
    group: Vec<Group>,
    extends: Option<String>,
    page: Option<Page>,
    #[serde(default)]
    section: Vec<Section>,
}

fn tomls(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root().join(dir)).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    v.sort();
    assert!(!v.is_empty(), "{dir} has no manifests");
    v
}

fn manifests() -> Vec<(String, Manifest)> {
    tomls("settings")
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p).unwrap();
            let m = toml::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, m)
        })
        .collect()
}

/// the shipped manifests only (`Registry::load_from` also pulls in whatever packages are installed,
/// whose gated sections may legitimately repeat keys): pages with their `extends` sections merged in
fn registry() -> Registry {
    let mut reg = Registry::default();
    let mut extra = vec![];
    for (_, m) in manifests() {
        let mut m = m;
        for s in &mut m.section {
            for f in &mut s.field {
                if f.scope.is_none() {
                    f.scope = s.scope;
                }
            }
        }
        reg.groups.extend(m.group);
        match (m.page, m.extends) {
            (Some(page), _) => reg.pages.push(kvarts_config::PageDef { page, sections: m.section }),
            (None, Some(id)) => extra.push((id, m.section)),
            _ => {}
        }
    }
    for (id, secs) in extra {
        reg.pages.iter_mut().find(|p| p.page.id == id).unwrap_or_else(|| panic!("extends the unknown page {id}")).sections.extend(secs);
    }
    reg
}

#[test]
fn every_settings_manifest_parses() {
    assert!(manifests().len() >= 25);
}

#[test]
fn file_names_start_with_a_sort_number() {
    for p in tomls("settings") {
        let n = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(n.len() > 3 && n[..2].chars().all(|c| c.is_ascii_digit()) && n.as_bytes()[2] == b'-', "{n}");
    }
}

#[test]
fn every_manifest_defines_a_page_or_extends_one_or_declares_groups() {
    for (name, m) in manifests() {
        assert!(m.page.is_some() || m.extends.is_some() || !m.group.is_empty(), "{name} defines nothing");
    }
}

#[test]
fn group_ids_are_unique() {
    let mut seen = BTreeMap::new();
    for (name, m) in manifests() {
        for g in m.group {
            if let Some(prev) = seen.insert(g.id.clone(), name.clone()) {
                panic!("group {:?} declared in both {prev} and {name}", g.id);
            }
        }
    }
    assert!(!seen.is_empty());
}

#[test]
fn page_ids_are_unique_and_belong_to_a_declared_group() {
    let ms = manifests();
    let groups: BTreeSet<String> = ms.iter().flat_map(|(_, m)| m.group.iter().map(|g| g.id.clone())).collect();
    let mut pages = BTreeMap::new();
    for (name, m) in &ms {
        if let Some(p) = &m.page {
            if let Some(prev) = pages.insert(p.id.clone(), name.clone()) {
                panic!("page {:?} defined in both {prev} and {name}", p.id);
            }
            assert!(groups.contains(&p.group), "{name}: page {:?} is in the unknown group {:?}", p.id, p.group);
        }
    }
}

#[test]
fn extending_manifests_name_an_existing_page() {
    let ms = manifests();
    let pages: BTreeSet<&str> = ms.iter().filter_map(|(_, m)| m.page.as_ref().map(|p| p.id.as_str())).collect();
    for (name, m) in &ms {
        if let Some(t) = &m.extends {
            assert!(pages.contains(t.as_str()), "{name} extends the unknown page {t:?}");
        }
    }
}

#[test]
fn every_page_has_a_title_and_something_to_show() {
    for p in &registry().pages {
        assert!(!p.page.title.get("en").is_empty(), "page {} has no title", p.page.id);
        assert!(p.sections.iter().any(|s| !s.field.is_empty()), "page {} has no fields", p.page.id);
    }
}

#[test]
fn field_keys_are_unique_across_the_whole_registry() {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let reg = registry();
    for p in &reg.pages {
        for s in &p.sections {
            for f in &s.field {
                // actions, info lines and shortcut rows name something other than a stored value
                if let Some(prev) = seen.insert(f.key.clone(), p.page.id.clone()) {
                    panic!("key {:?} is declared on page {prev} and on page {}", f.key, p.page.id);
                }
            }
        }
    }
    assert!(seen.len() > 100);
}

#[test]
fn a_section_shows_only_keys_of_other_pages_that_exist() {
    let reg = registry();
    for p in &reg.pages {
        for key in p.sections.iter().flat_map(|s| &s.also) {
            assert!(reg.field(key).is_some(), "{key} on page {} is declared nowhere", p.page.id);
            assert!(!p.sections.iter().any(|s| s.field.iter().any(|f| f.key == *key)), "{key} is on page {} already", p.page.id);
        }
    }
}

#[test]
fn keys_look_like_dotted_lowercase_names() {
    for f in registry().fields() {
        assert!(!f.key.is_empty() && !f.key.starts_with('.') && !f.key.ends_with('.') && !f.key.contains(".."), "{:?}", f.key);
        // a row for a key of another program is kept where the Shortcuts page keeps it: under the action's own name
        if f.key.starts_with("keys.sys.") {
            assert_eq!(f.kind, Kind::Shortcut, "{:?}", f.key);
            let (component, name) = f.shortcut.as_deref().and_then(|a| a.split_once('/')).unwrap();
            assert_eq!(f.key, format!("keys.sys.{component}.{name}"));
            continue;
        }
        assert!(f.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')), "{:?}", f.key);
    }
}

#[test]
fn live_fields_name_a_known_property() {
    const KNOWN: [&str; 17] = [
        "device", "enabled", "pointerAcceleration", "accelProfile", "leftHanded", "middleEmulation",
        "scrollFactor", "naturalScroll", "scrollMethod", "scrollOnButtonDown",
        "tapToClick", "tapAndDrag", "tapDragLock", "clickMethod", "lmrTapButtonMap",
        "disableWhileTyping", "disableEventsOnExternalMouse",
    ];
    for f in registry().fields() {
        if let Some(p) = &f.live {
            assert!(KNOWN.contains(&p.as_str()), "{}: unknown live property {p:?}", f.key);
            assert!(f.apply.is_none(), "{}: a live field is applied by writing it", f.key);
        }
    }
}

#[test]
fn section_ids_are_unique_within_a_page() {
    for p in &registry().pages {
        let mut seen = BTreeSet::new();
        for s in p.sections.iter().filter(|s| !s.id.is_empty()) {
            assert!(seen.insert(s.id.clone()), "page {}: section id {:?} repeats", p.page.id, s.id);
        }
    }
}

#[test]
fn choice_values_are_unique_per_field_and_the_default_is_one_of_them() {
    for f in registry().fields().filter(|f| f.kind == Kind::Choice) {
        let mut seen = BTreeSet::new();
        for c in &f.choices {
            assert!(seen.insert(c.value.clone()), "{}: choice {:?} repeats", f.key, c.value);
        }
        // (the list of mice is KWin's; the applications of a `state` field are the installed ones)
        if f.source.is_none() && f.state.is_none() && f.live.as_deref() != Some("device") {
            assert!(!f.choices.is_empty(), "{} offers nothing", f.key);
            if let Some(toml::Value::String(d)) = &f.default {
                assert!(f.choices.iter().any(|c| &c.value == d), "{}: default {d:?} is not offered", f.key);
            }
        }
    }
}

#[test]
fn numeric_ranges_are_ordered_and_defaults_inside() {
    for f in registry().fields().filter(|f| matches!(f.kind, Kind::Number | Kind::Slider)) {
        if let (Some(lo), Some(hi)) = (f.min, f.max) {
            assert!(lo <= hi, "{}: min {lo} > max {hi}", f.key);
            let d = Registry::default_of(f).as_f64().unwrap_or_else(|| panic!("{}: default is not a number", f.key));
            assert!(d >= lo && d <= hi, "{}: default {d} outside {lo}..{hi}", f.key);
        }
        if let Some(s) = f.step {
            assert!(s > 0.0, "{}: step {s}", f.key);
        }
        if f.kind == Kind::Slider {
            assert!(f.min.is_some() && f.max.is_some(), "{}: a slider needs min and max", f.key);
        }
    }
}

#[test]
fn defaults_have_the_type_of_their_kind() {
    for f in registry().fields() {
        let Some(d) = &f.default else { continue };
        match f.kind {
            Kind::Toggle => assert!(d.is_bool(), "{}", f.key),
            Kind::Number | Kind::Slider => assert!(d.is_integer() || d.is_float(), "{}", f.key),
            Kind::Choice | Kind::Text | Kind::Password | Kind::Color | Kind::Gallery | Kind::Buttons | Kind::Parts => assert!(d.is_str(), "{}", f.key),
            Kind::Binds | Kind::Shortcut | Kind::Commands => assert!(d.is_array(), "{}", f.key),
            _ => {}
        }
    }
}

#[test]
fn colour_defaults_are_empty_or_hex() {
    for f in registry().fields().filter(|f| f.kind == Kind::Color) {
        if let Some(toml::Value::String(s)) = &f.default {
            assert!(s.is_empty() || kvarts_config::theme::is_hex(s), "{}: {s:?}", f.key);
        }
    }
}

#[test]
fn shortcut_fields_name_their_action_and_actions_have_a_button() {
    for f in registry().fields() {
        if f.kind == Kind::Shortcut {
            let sc = f.shortcut.as_deref().unwrap_or_else(|| panic!("{} has no shortcut", f.key));
            assert!(sc.contains('/') && !sc.starts_with('/') && !sc.ends_with('/'), "{}: {sc:?}", f.key);
        }
        if f.kind == Kind::Binds {
            assert!(!f.actions.is_empty() || f.source.is_some(), "{}: binds need actions", f.key);
        }
    }
}

#[test]
fn shortcut_actions_are_not_bound_twice() {
    let mut seen = BTreeMap::new();
    for f in registry().fields().filter(|f| f.kind == Kind::Shortcut) {
        let sc = f.shortcut.clone().unwrap();
        if let Some(prev) = seen.insert(sc.clone(), f.key.clone()) {
            panic!("shortcut {sc:?} is edited by both {prev} and {}", f.key);
        }
    }
}

#[test]
fn package_galleries_name_their_source() {
    for f in registry().fields().filter(|f| f.kind == Kind::Packages) {
        assert!(f.source.as_deref().is_some_and(|s| !s.is_empty()), "{} has no source", f.key);
    }
}

#[test]
fn conditions_refer_to_settings_that_exist() {
    let reg = registry();
    let known: BTreeSet<&str> = reg.fields().map(|f| f.key.as_str()).collect();
    let check = |owner: &str, w: &Option<kvarts_config::schema::When>| {
        for c in w.iter().flat_map(|w| w.conds()) {
            assert!(known.contains(c.key.as_str()), "{owner}: `when` watches the unknown setting {:?}", c.key);
        }
    };
    for p in &reg.pages {
        for s in &p.sections {
            check(&format!("{}/{}", p.page.id, s.id), &s.when);
            for f in &s.field {
                check(&f.key, &f.when);
            }
        }
    }
}

#[test]
fn a_condition_is_not_a_field_depending_on_itself() {
    for f in registry().fields() {
        for c in f.when.iter().flat_map(|w| w.conds()) {
            assert_ne!(c.key, f.key, "{} depends on itself", f.key);
        }
    }
}

#[test]
fn scopes_are_only_global_or_monitor_and_monitor_fields_are_stored_values() {
    for f in registry().fields().filter(|f| f.per_monitor()) {
        assert!(!matches!(f.kind, Kind::Action | Kind::Info | Kind::Displays | Kind::Gallery), "{} cannot be per monitor", f.key);
        assert_eq!(f.scope, Some(Scope::Monitor));
    }
}

#[test]
fn apply_templates_use_balanced_braces() {
    for f in registry().fields() {
        if let Some(a) = &f.apply {
            assert_eq!(a.matches('{').count(), a.matches('}').count(), "{}: {a:?}", f.key);
        }
    }
}

#[test]
fn info_fields_are_known_to_the_about_page() {
    let known = ["about.os", "about.kvarts", "about.kwin", "about.kernel", "about.host", "about.model", "about.cpu", "about.gpu", "about.memory", "about.disk", "about.disks", "about.uptime"];
    for f in registry().fields().filter(|f| f.kind == Kind::Info) {
        assert!(known.contains(&f.key.as_str()) || !f.key.starts_with("about."), "{} has no value provider", f.key);
    }
}

// ---- themes ---------------------------------------------------------------------------------

#[test]
fn every_theme_file_parses_and_ids_are_unique() {
    let mut ids = BTreeMap::new();
    for p in tomls("themes") {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let v: toml::Table = toml::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let id = v.get("theme").and_then(|t| t.get("id")).and_then(|i| i.as_str()).map(str::to_string).unwrap_or_else(|| p.file_stem().unwrap().to_string_lossy().to_string());
        if let Some(prev) = ids.insert(id.clone(), name.clone()) {
            panic!("theme id {id:?} in both {prev} and {name}");
        }
    }
}

#[test]
fn themes_load_with_the_default_present() {
    let t = Themes::load_from(&[root().join("themes")]);
    let d = t.get(kvarts_config::theme::DEFAULT_THEME);
    assert_eq!(d.id, kvarts_config::theme::DEFAULT_THEME);
    assert!(!d.colors.is_empty() && !d.fonts.is_empty());
}

#[test]
fn theme_colours_are_hex_and_cover_every_token() {
    let t = Themes::load_from(&[root().join("themes")]);
    let tokens = t.all_color_tokens();
    assert!(tokens.len() > 15);
    // these are taken from others when a theme does not name them
    let derived = ["accent-ink", "accent-soft", "accent-soft-ink"];
    for p in tomls("themes") {
        let id = p.file_stem().unwrap().to_string_lossy().to_string();
        let def = t.get(&id);
        for (k, v) in &def.colors {
            assert!(kvarts_config::theme::is_hex(v), "{id}: colour {k} = {v:?}");
        }
        if def.meta.extends.is_none() {
            for k in tokens.iter().filter(|k| !derived.contains(&k.as_str())) {
                assert!(def.colors.contains_key(k), "{id} lacks the colour token {k}");
            }
        }
        assert!(def.shape.values().all(|v| *v >= 0.0), "{id}: negative shape");
    }
}

/// keys declared by the shipped manifests and by the settings of the built-in packages (animations etc.)
fn known_keys() -> BTreeSet<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.file_name().is_some_and(|n| n == "settings.toml") {
                out.push(p);
            }
        }
    }
    let mut keys: BTreeSet<String> = registry().fields().map(|f| f.key.clone()).collect();
    let mut files = vec![];
    walk(&root().join("packages"), &mut files);
    for f in files {
        let m: Manifest = toml::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        keys.extend(m.section.iter().flat_map(|s| s.field.iter().map(|f| f.key.clone())));
    }
    keys
}

#[test]
fn theme_settings_name_existing_settings() {
    let known = known_keys();
    let t = Themes::load_from(&[root().join("themes")]);
    for p in tomls("themes") {
        let id = p.file_stem().unwrap().to_string_lossy().to_string();
        for k in t.get(&id).settings.keys() {
            assert!(known.contains(k), "theme {id} sets {k:?}, which no manifest declares");
        }
    }
}

#[test]
fn theme_settings_have_the_type_the_field_expects() {
    let reg = registry();
    let t = Themes::load_from(&[root().join("themes")]);
    for p in tomls("themes") {
        let id = p.file_stem().unwrap().to_string_lossy().to_string();
        for (k, v) in &t.get(&id).settings {
            let Some(f) = reg.field(k) else { continue };
            match f.kind {
                Kind::Toggle => assert!(v.is_boolean(), "{id}: {k} = {v}"),
                Kind::Number | Kind::Slider => assert!(v.is_number(), "{id}: {k} = {v}"),
                Kind::Choice | Kind::Text | Kind::Color => assert!(v.is_string(), "{id}: {k} = {v}"),
                Kind::Binds | Kind::Shortcut | Kind::Commands => assert!(v.is_array(), "{id}: {k} = {v}"),
                _ => {}
            }
        }
    }
}

#[test]
fn slots_toml_parses_with_unique_slot_keys() {
    let text = std::fs::read_to_string(root().join("slots.toml")).unwrap();
    let v: toml::Table = toml::from_str(&text).unwrap();
    assert!(!v.is_empty());
}

#[test]
fn package_settings_extend_a_page_and_do_not_define_one() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.file_name().is_some_and(|n| n == "settings.toml") {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    walk(&root().join("packages"), &mut files);
    let reg = registry();
    for f in files {
        let m: Manifest = toml::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert!(m.page.is_none(), "{}: a package's settings must not define a page", f.display());
        let target = m.extends.unwrap_or_else(|| panic!("{}: needs extends = \"<page>\"", f.display()));
        assert!(reg.resolve_page(&target).is_some(), "{}: extends the unknown page {target:?}", f.display());
        for s in &m.section {
            for fl in &s.field {
                assert!(fl.apply.is_none(), "{}: {} brings a shell command", f.display(), fl.key);
            }
        }
    }
}
