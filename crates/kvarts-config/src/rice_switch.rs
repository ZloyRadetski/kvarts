//! Switching from one rice to another: which of the user's own settings cover the new one, taking them out of its way, and giving
//! them back when the user returns to the rice they were set in.
use crate::preview::theme_override;
use crate::rice::{owns, theme_id, DEFAULT_RICE};
use crate::store::{monitor_key, split_monitor_key, Store};
use crate::{Registry, Themes};
use anyhow::Result;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

/// a setting the user has changed that covers what the rice says
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    /// as `Store::look` names it: `@<monitor>/<key>` is one monitor's own value
    pub key: String,
    pub mine: Json,
    /// what the rice gives instead; null for a colour, font or shape changed by hand, which goes back to the theme's
    pub theirs: Json,
}

impl Own {
    /// the setting without the monitor
    pub fn field(&self) -> &str {
        split_monitor_key(&self.key).map(|(_, k)| k).unwrap_or(&self.key)
    }
}

pub fn chosen(st: &Store) -> String {
    st.get("rice.name").and_then(|v| v.as_str().map(str::to_owned)).filter(|v| !v.is_empty()).unwrap_or_else(|| DEFAULT_RICE.into())
}

/// the user's settings that would keep `rice` from showing as it was made
pub fn covering(st: &Store, reg: &Registry, themes: &Themes, rice: &str) -> Vec<Own> {
    let Some(r) = themes.rices.get(rice) else { return vec![] };
    let gives = themes.defaults(&|k| match k {
        "rice.name" => Some(json!(rice)),
        "theme.name" => None,
        _ => st.get(k),
    });
    let mut out = vec![];
    for (key, theirs) in gives.iter().chain(r.settings.get_key_value("theme.name")) {
        if let Some(mine) = st.get(key).filter(|v| v != theirs) {
            out.push(Own { key: key.clone(), mine, theirs: theirs.clone() });
        }
        for (id, mine) in st.monitor_overrides(reg, key).into_iter().filter(|(_, v)| v != theirs) {
            out.push(Own { key: monitor_key(&id, key), mine, theirs: theirs.clone() });
        }
    }
    // the rice has its own colours: those changed by hand were changed on top of other ones
    if r.settings.contains_key("theme.name") {
        out.extend(st.stored().into_iter().filter(|(k, _)| theme_override(k)).map(|(key, mine)| Own { key, mine, theirs: Json::Null }));
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out.dedup_by(|a, b| a.key == b.key);
    out
}

/// values taken out of the way of another rice while `rice` was in use; they belong to the profile
fn kept_file(st: &Store, rice: &str) -> PathBuf {
    st.path.with_file_name("rices").join(format!("{rice}.json"))
}

fn kept(file: &Path) -> serde_json::Map<String, Json> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn put(st: &mut Store, reg: &Registry, key: &str, v: &Json) {
    match split_monitor_key(key) {
        Some((id, k)) => {
            let _ = st.set_monitor(reg, id, k, v);
        }
        None => st.set(key, v),
    }
}

/// Choose `rice` in `st` (which the caller saves), taking the settings `take` out of its way. What was taken away when the user left
/// `rice` before comes back, unless it was set anew. Returns the keys that came back.
pub fn switch(st: &mut Store, reg: &Registry, rice: &str, take: &[String]) -> Result<Vec<String>> {
    let from = chosen(st);
    if !take.is_empty() {
        let file = kept_file(st, &from);
        let mut k = kept(&file);
        for key in take {
            if let Some(v) = st.look(key) {
                k.insert(key.clone(), v);
            }
            match split_monitor_key(key) {
                Some((id, field)) => st.remove_monitor(id, field),
                None => st.remove(key),
            }
        }
        // written before anything is removed for good: `st` is saved by the caller afterwards
        crate::store::write_atomic(&file, &serde_json::to_string_pretty(&k)?)?;
    }
    let mut back = vec![];
    if from != rice {
        for (key, v) in kept(&kept_file(st, rice)) {
            if st.look(&key).is_none() {
                put(st, reg, &key, &v);
                back.push(key);
            }
        }
    }
    if rice == DEFAULT_RICE {
        st.remove("rice.name");
    } else {
        st.set("rice.name", &json!(rice));
    }
    Ok(back)
}

/// after `switch` was saved: the values that came back are the user's settings again
pub fn forget_kept(st: &Store, rice: &str) {
    let _ = std::fs::remove_file(kept_file(st, rice));
}

/// where something of `rice` is in use: (profile, setting; `rice.name` when the profile has the whole rice)
pub fn used_in(dir: &Path, rice: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    for profile in crate::store::profiles(dir) {
        let st = Store::load_profile(dir, &profile);
        for (key, value) in st.stored() {
            let Some(value) = value.as_str() else { continue };
            let field = split_monitor_key(&key).map(|(_, k)| k).unwrap_or(&key);
            let mine = match field {
                "rice.name" => value == rice,
                "theme.name" => value == theme_id(rice),
                // the default rice's packages are Kvarts' own and stay
                k => rice != DEFAULT_RICE && k.starts_with("slot.") && owns(rice, value),
            };
            if mine {
                v.push((profile.clone(), key.clone()));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rices, Slots};

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn file(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn setup(name: &str) -> (Tmp, Store, Registry, Themes) {
        let d = std::env::temp_dir().join(format!("kvarts-switch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        file(&d.join("rices/glass/kvarts.toml"), "api = 1\nkind = \"rice\"\n");
        file(&d.join("rices/glass/theme.toml"), "[theme]\nname = \"Glass\"\n[colors]\naccent = \"#0a84ff\"\n");
        file(&d.join("rices/glass/settings.toml"), "[slot]\nnotifications = \"compact\"\n[anim]\nscale = 1.5\n");
        let st = Store::load_in(&d.join("config"));
        let rices = Rices::load_from(&[(d.join("rices"), false)], &Slots::builtin());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        (Tmp(d), st, Registry::load_from(&[root.join("settings")]), Themes::load_with(&[root.join("themes")], rices))
    }

    #[test]
    fn my_settings_are_listed_taken_away_and_given_back() {
        let (t, mut st, reg, themes) = setup("back");
        st.set("slot.notifications", &json!("classic"));
        st.set("theme.colors.accent", &json!("#ff0000"));
        st.set("anim.scale", &json!(1.5));
        st.set("locale.lang", &json!("ru"));
        let own = covering(&st, &reg, &themes, "glass");
        assert_eq!(own.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["slot.notifications", "theme.colors.accent"], "the same value and a setting the rice says nothing of are not in the way");
        assert_eq!(own[0].theirs, json!("compact"));

        let take: Vec<String> = own.into_iter().map(|o| o.key).collect();
        assert!(switch(&mut st, &reg, "glass", &take).unwrap().is_empty());
        st.save().unwrap();
        assert_eq!((st.get("slot.notifications"), st.get("rice.name")), (None, Some(json!("glass"))));
        assert_eq!(st.effective(&reg, &themes, "slot.notifications"), Some(json!("compact")));
        assert_eq!(used_in(&t.0.join("config"), "glass"), [("default".to_string(), "rice.name".to_string())]);

        // back to Kvarts: what was set anew meanwhile stays, the rest returns
        st.set("theme.colors.accent", &json!("#00ff00"));
        assert_eq!(switch(&mut st, &reg, "kvarts", &[]).unwrap(), ["slot.notifications"]);
        forget_kept(&st, "kvarts");
        assert_eq!((st.get("slot.notifications"), st.get("rice.name")), (Some(json!("classic")), None));
        assert_eq!(st.get("theme.colors.accent"), Some(json!("#00ff00")));
        assert!(used_in(&t.0.join("config"), "glass").len() == 1, "the file on the disk is as it was saved");
    }

    #[test]
    fn keeping_mine_changes_one_setting() {
        let (_t, mut st, reg, themes) = setup("keep");
        st.set("slot.notifications", &json!("classic"));
        let before = st.stored();
        switch(&mut st, &reg, "glass", &[]).unwrap();
        let after: std::collections::BTreeMap<_, _> = st.stored().into_iter().filter(|(k, _)| k != "rice.name").collect();
        assert_eq!(before, after);
        assert_eq!(st.effective(&reg, &themes, "slot.notifications"), Some(json!("classic")));
    }
}
