//! Global shortcuts. KGlobalAccel (inside KWin) knows every one of them; Kvarts' own are the component
//! `kvarts`, KWin's and other programs' are only borrowed: their keys are remembered before a change, because
//! `kglobalshortcutsrc` is shared with the Plasma session and must be left as it was.

mod names;
mod saved;
pub mod accel;
mod query;

pub use names::{code, format, modifiers, mouse, parse, pressed, title, title_binding, xf86, MOUSE, TITLE};
pub use query::KeyQuery;
pub use saved::{original, restore_file, Saved};

use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

/// the component Kvarts registers its own actions under
pub const OWN: &str = "kvarts";

/// where the settings keep the keys of the actions that no manifest lists: `keys.sys.<component>.<action>`
pub const SYSTEM: &str = "keys.sys";

/// the settings key of an action; a dot would start a new table
pub fn system_key(a: &Action) -> String {
    let part = |s: &str| s.replace('%', "%25").replace('.', "%2E");
    format!("{SYSTEM}.{}.{}", part(&a.component), part(&a.name))
}

/// one part of such a key, as it was
pub fn system_name(part: &str) -> String {
    part.replace("%2E", ".").replace("%25", "%")
}

/// one action of one component
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Action {
    pub component: String,
    pub name: String,
}

impl Action {
    pub fn new(component: &str, name: &str) -> Action {
        Action { component: component.into(), name: name.into() }
    }
    /// "kwin/Window Close"
    pub fn from_id(id: &str) -> Option<Action> {
        id.split_once('/').map(|(c, n)| Action::new(c, n))
    }
}

/// what one action should have; `title` is used when it is registered (our own actions)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub action: Action,
    pub title: String,
    pub keys: Vec<String>,
}

/// Make the keys exactly `wanted`: first everything borrowed before is given back, then each wanted key is
/// taken from whoever holds it. The same list twice therefore ends in the same state.
pub fn apply(bus: &accel::Accel, wanted: &[Wanted]) -> Result<()> {
    let mut saved = Saved::load();
    saved.give_back(bus)?;
    let ours: BTreeSet<&str> = wanted.iter().filter(|w| w.action.component == OWN).map(|w| w.action.name.as_str()).collect();
    // custom commands that were deleted
    for name in bus.names(OWN)?.into_iter().filter(|n| !ours.contains(n.as_str())) {
        bus.unregister(&Action::new(OWN, &name))?;
    }
    for w in wanted.iter().filter(|w| w.action.component == OWN) {
        bus.register(&w.action, &w.title)?;
        bus.set(&w.action, &[])?;
    }
    // a key the user gave to two actions goes to the first
    let mut used = BTreeSet::new();
    let mut plan: BTreeMap<Action, Vec<i32>> = BTreeMap::new();
    for w in wanted {
        let codes = w.keys.iter().filter_map(|k| parse(k)).filter(|c| used.insert(*c)).collect();
        plan.insert(w.action.clone(), codes);
    }
    for (action, codes) in &plan {
        for &code in codes {
            for holder in bus.holders(code)? {
                if &holder == action || plan.contains_key(&holder) {
                    continue; // planned actions get their own list below
                }
                let keys: Vec<i32> = bus.keys(&holder)?.into_iter().filter(|k| *k != code).collect();
                saved.remember(bus, &holder)?;
                bus.set(&holder, &keys)?;
            }
        }
        if action.component != OWN {
            saved.remember(bus, action)?;
        }
    }
    // borrowed actions first let go of their keys, so ours and theirs can trade them
    for action in plan.keys().filter(|a| a.component != OWN) {
        bus.set(action, &[])?;
    }
    for (action, codes) in &plan {
        bus.set(action, codes)?;
    }
    saved.store()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_from_id() {
        assert_eq!(Action::from_id("kwin/Window Close"), Some(Action::new("kwin", "Window Close")));
        assert_eq!(Action::from_id("x.desktop/_launch"), Some(Action::new("x.desktop", "_launch")));
        assert_eq!(Action::from_id("nope"), None);
        assert_eq!(Action::from_id(""), None);
    }

    #[test]
    fn action_from_id_splits_on_first_slash() {
        assert_eq!(Action::from_id("a/b/c"), Some(Action::new("a", "b/c")));
        assert_eq!(Action::from_id("/x"), Some(Action::new("", "x")));
        assert_eq!(Action::from_id("a/"), Some(Action::new("a", "")));
    }

    #[test]
    fn actions_order_by_component_then_name() {
        let mut v = vec![Action::new("b", "a"), Action::new("a", "z"), Action::new("a", "b")];
        v.sort();
        assert_eq!(v, [Action::new("a", "b"), Action::new("a", "z"), Action::new("b", "a")]);
    }

    #[test]
    fn system_keys_keep_dots() {
        let a = Action::new("org.kde.spectacle.desktop", "50% a.b");
        let key = system_key(&a);
        let parts: Vec<String> = key.split('.').skip(2).map(system_name).collect();
        assert_eq!(parts, [a.component, a.name]);
    }

    #[test]
    fn own_component_is_kvarts() {
        assert_eq!(OWN, "kvarts");
    }

    #[test]
    fn wanted_equality() {
        let a = Wanted { action: Action::new(OWN, "x"), title: "X".into(), keys: vec!["Meta+X".into()] };
        assert_eq!(a, a.clone());
    }
}
