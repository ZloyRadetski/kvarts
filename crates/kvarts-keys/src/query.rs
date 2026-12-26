//! Keys as typed into a search box: "super + L", "win alt +", "вин д", "ctrl shift esc".

use crate::names::{self, ALT, CTRL, META, SHIFT};

const MOD_WORDS: &[(&str, i32)] = &[
    ("meta", META), ("super", META), ("win", META), ("windows", META), ("мета", META), ("супер", META), ("вин", META),
    ("ctrl", CTRL), ("control", CTRL), ("ктрл", CTRL), ("контрол", CTRL),
    ("alt", ALT), ("альт", ALT),
    ("shift", SHIFT), ("шифт", SHIFT),
];

/// other words for keys, as `names::format` calls them
const KEY_WORDS: &[(&str, &[&str])] = &[
    ("escape", &["Esc"]), ("enter", &["Return", "Enter"]), ("return", &["Return", "Enter"]), ("энтер", &["Return", "Enter"]),
    ("пробел", &["Space"]), ("таб", &["Tab"]), ("tab", &["Tab", "Backtab"]), ("delete", &["Del"]), ("insert", &["Ins"]),
    ("pageup", &["PgUp"]), ("pagedown", &["PgDown"]), ("prtsc", &["Print"]), ("printscreen", &["Print"]),
    ("вверх", &["Up"]), ("вниз", &["Down"]), ("влево", &["Left"]), ("вправо", &["Right"]),
    ("wheel", &["WheelUp", "WheelDown"]), ("колесо", &["WheelUp", "WheelDown"]),
];

#[derive(Debug, PartialEq)]
pub struct KeyQuery {
    mods: i32,
    /// the codes (without modifiers) any of which will do; empty = whatever the key
    keys: Vec<i32>,
    /// written as keys ("alt tab", "super +"), so not to be looked up as text as well
    pub only_keys: bool,
}

/// the modifiers and the key of a binding; Super pressed alone is the modifier and no key
fn split(code: i32) -> (i32, Option<i32>) {
    let mods = code & (META | CTRL | ALT | SHIFT);
    let key = code - mods;
    if Some(key) == names::parse("Meta") { (mods | META, None) } else { (mods, Some(key)) }
}

fn keys_of(word: &str) -> Vec<i32> {
    let code = |n: &str| names::parse(n).or_else(|| names::mouse(&format!("Meta+{n}")).map(|c| c - META));
    if let Some((_, all)) = KEY_WORDS.iter().find(|(w, _)| *w == word) {
        return all.iter().filter_map(|n| code(n)).collect();
    }
    let mut chars = word.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        // one character: whatever the layout it was typed in
        return names::latin(c).and_then(|c| code(&c.to_string())).into_iter().collect();
    }
    let button = names::MOUSE.iter().find(|b| b.eq_ignore_ascii_case(word));
    button.and_then(|b| code(b)).or_else(|| code(word)).or_else(|| code(&title_case(word))).into_iter().collect()
}

/// "f5" -> "F5"
fn title_case(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl KeyQuery {
    /// `None` when the text is not about keys and is to be searched as words
    pub fn parse(text: &str) -> Option<KeyQuery> {
        let mut text = text.trim().to_lowercase();
        let mut keys = vec![];
        // the plus key itself: "super ++"
        if let Some(rest) = text.strip_suffix("++") {
            keys = keys_of("+");
            text = rest.to_string();
        }
        let plus = text.contains('+');
        let words: Vec<&str> = text.split(|c: char| c == '+' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
        let mut mods = 0;
        for (i, w) in words.iter().enumerate() {
            if let Some((_, bit)) = MOD_WORDS.iter().find(|(n, _)| n == w) {
                mods |= bit;
                continue;
            }
            let found = keys_of(w);
            if !found.is_empty() && keys.is_empty() {
                keys = found;
                continue;
            }
            // the last word still being typed: "super + sh"
            let begun = MOD_WORDS.iter().map(|(n, _)| n).chain(KEY_WORDS.iter().map(|(n, _)| n)).any(|n| n.starts_with(w));
            if i + 1 != words.len() || !begun || !(plus || mods != 0) {
                return None;
            }
        }
        let only_keys = mods != 0 || plus;
        (only_keys || !keys.is_empty()).then_some(KeyQuery { mods, keys, only_keys })
    }

    /// `None` = the binding is not what was asked for; `Some(true)` = it is exactly that, with nothing on top
    pub fn matches(&self, binding: &str) -> Option<bool> {
        let (mods, key) = split(names::code(binding)?);
        let key_ok = self.keys.is_empty() || key.is_some_and(|k| self.keys.contains(&k));
        (mods & self.mods == self.mods && key_ok).then(|| mods == self.mods && (key.is_none() || !self.keys.is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(query: &str, binding: &str) -> Option<bool> {
        KeyQuery::parse(query)?.matches(binding)
    }

    #[test]
    fn keys_typed_in_many_ways() {
        for q in ["super + L", "Super+l", "win l", "meta + д", "вин l"] {
            assert_eq!(hit(q, "Meta+L"), Some(true), "{q}");
            assert_eq!(hit(q, "Meta+Shift+L"), Some(false), "{q}");
            assert_eq!(hit(q, "Meta+K"), None, "{q}");
            assert_eq!(hit(q, "Ctrl+L"), None, "{q}");
        }
    }

    #[test]
    fn modifiers_alone_take_any_key() {
        assert_eq!(hit("win alt +", "Meta+Alt+Left"), Some(false));
        assert_eq!(hit("win alt +", "Meta+Left"), None);
        assert_eq!(hit("super + sh", "Meta+W"), Some(false));
        assert_eq!(hit("win", "Meta"), Some(true));
    }

    #[test]
    fn named_keys_buttons_and_title_bar() {
        assert_eq!(hit("alt tab", "Alt+Tab"), Some(true));
        assert_eq!(hit("ctrl shift escape", "Ctrl+Shift+Esc"), Some(true));
        assert_eq!(hit("super колесо", "Meta+WheelUp"), Some(true));
        assert_eq!(hit("super mmb", "Meta+MMB"), Some(true));
        assert_eq!(hit("super ++", "Meta++"), Some(true));
        assert_eq!(hit("f5", "F5"), Some(true));
        assert!(!KeyQuery::parse("print").unwrap().only_keys);
    }

    #[test]
    fn words_stay_words() {
        for q in ["закрыть окно", "window close", "win 10", "panel"] {
            assert_eq!(KeyQuery::parse(q), None, "{q}");
        }
    }
}
