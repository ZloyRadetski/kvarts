//! "Meta+Shift+E" <-> the Qt key code KGlobalAccel speaks.

pub(crate) const SHIFT: i32 = 0x0200_0000;
pub(crate) const CTRL: i32 = 0x0400_0000;
pub(crate) const ALT: i32 = 0x0800_0000;
pub(crate) const META: i32 = 0x1000_0000;
const MODS: [(i32, &str); 4] = [(META, "Meta"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];

/// keys that are not a printable character
const SPECIAL: &[(i32, &str)] = &[
    (0x20, "Space"), (0x0100_0000, "Esc"), (0x0100_0001, "Tab"), (0x0100_0002, "Backtab"),
    (0x0100_0003, "Backspace"), (0x0100_0004, "Return"), (0x0100_0005, "Enter"), (0x0100_0006, "Ins"),
    (0x0100_0007, "Del"), (0x0100_0008, "Pause"), (0x0100_0009, "Print"), (0x0100_000a, "SysReq"),
    (0x0100_0010, "Home"), (0x0100_0011, "End"), (0x0100_0012, "Left"), (0x0100_0013, "Up"),
    (0x0100_0014, "Right"), (0x0100_0015, "Down"), (0x0100_0016, "PgUp"), (0x0100_0017, "PgDown"),
    (0x0100_0022, "Meta"), (0x0100_0025, "NumLock"), (0x0100_0026, "ScrollLock"), (0x0100_0055, "Menu"),
    (0x0100_0061, "Back"), (0x0100_0070, "Volume Down"), (0x0100_0071, "Volume Mute"),
    (0x0100_0072, "Volume Up"), (0x0100_0080, "Media Play"), (0x0100_0081, "Media Stop"),
    (0x0100_0082, "Media Previous"), (0x0100_0083, "Media Next"), (0x0100_00b2, "Monitor Brightness Up"),
    (0x0100_00b3, "Monitor Brightness Down"), (0x0100_0090, "Home Page"), (0x0100_0092, "Search"),
    (0x0100_00cb, "Calculator"), (0x0100_00a0, "Launch Mail"),
    (0x0100_0020, "Shift"), (0x0100_0023, "Alt"), (0x0100_00ba, "Screen Saver"),
    (0x0100_0062, "Forward"), (0x0100_0063, "Stop"), (0x0100_0064, "Refresh"),
    (0x0100_0084, "Media Record"), (0x0100_0085, "Media Pause"), (0x0100_0091, "Favorites"), (0x0100_00a1, "Launch Media"),
    (0x0100_00a2, "Launch 0"), (0x0100_00a3, "Launch 1"), (0x0100_00a4, "Launch 2"), (0x0100_00a5, "Launch 3"),
    (0x0100_00a6, "Launch 4"), (0x0100_00a7, "Launch 5"), (0x0100_00a8, "Launch 6"), (0x0100_00a9, "Launch 7"),
    (0x0100_00aa, "Launch 8"), (0x0100_00ab, "Launch 9"), (0x0100_00ac, "Launch A"), (0x0100_00ad, "Launch B"),
    (0x0100_00ae, "Launch C"), (0x0100_00af, "Launch D"), (0x0100_00b0, "Launch E"), (0x0100_00b1, "Launch F"),
    (0x0100_010e, "Launch G"), (0x0100_010f, "Launch H"),
    (0x0100_00b4, "Keyboard Light On/Off"), (0x0100_00b5, "Keyboard Brightness Up"),
    (0x0100_00b6, "Keyboard Brightness Down"), (0x0100_00b7, "Power Off"), (0x0100_00b8, "Wake Up"),
    (0x0100_00b9, "Eject"), (0x0100_00bb, "WWW"), (0x0100_00d5, "Explorer"), (0x0100_00f1, "Tools"),
    (0x0100_010b, "Power Down"), (0x0100_0110, "Touchpad Toggle"), (0x0100_0111, "Touchpad On"),
    (0x0100_0112, "Touchpad Off"), (0x0100_0113, "Microphone Mute"), (0x0102_0004, "Sleep"),
];
const F1: i32 = 0x0100_0030;

/// the code of "Meta+Shift+E"; `None` for a name this table does not know
pub fn parse(s: &str) -> Option<i32> {
    let mut mods = 0;
    let mut rest = s.trim();
    'outer: loop {
        for (bit, name) in MODS {
            if let Some(r) = rest.strip_prefix(name).and_then(|r| r.strip_prefix('+')).filter(|r| !r.is_empty()) {
                mods |= bit;
                rest = r;
                continue 'outer;
            }
        }
        break;
    }
    if let Some((code, _)) = SPECIAL.iter().find(|(_, n)| n.eq_ignore_ascii_case(rest)) {
        return Some(mods | code);
    }
    if let Some(n) = rest.strip_prefix('F').and_then(|n| n.parse::<i32>().ok()).filter(|n| (1..=35).contains(n)) {
        return Some(mods | (F1 + n - 1));
    }
    // a key without a name, as `format` writes it
    if let Some(hex) = rest.strip_prefix('#').filter(|h| !h.is_empty()) {
        return i32::from_str_radix(hex, 16).ok().map(|c| mods | c);
    }
    let mut chars = rest.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_graphic() => Some(mods | c.to_ascii_uppercase() as i32),
        _ => None,
    }
}

/// mouse buttons and wheel steps a shortcut can end in; "Left" and "Right" are the arrow keys, hence the short names
pub const MOUSE: [&str; 7] = ["LMB", "MMB", "RMB", "Mouse4", "Mouse5", "WheelUp", "WheelDown"];

/// the code of "Meta+Mouse4"; `None` without Super or Alt (a bare button would be taken from every program)
pub fn mouse(s: &str) -> Option<i32> {
    let (mods, button) = s.trim().rsplit_once('+')?;
    let index = MOUSE.iter().position(|b| *b == button)?;
    let mut bits = 0;
    for part in mods.split('+') {
        bits |= MODS.iter().find(|(_, n)| *n == part)?.0;
    }
    (bits & (META | ALT) != 0).then_some(bits | (0x7000 + index as i32))
}

/// clicks on a window's title bar: KWin's own bindings, so only the buttons and actions it has
pub const TITLE: [&str; 3] = ["TitleMMB", "TitleRMB", "TitleWheel"];

pub fn title(s: &str) -> Option<i32> {
    TITLE.iter().position(|t| *t == s).map(|i| 0x7100 + i as i32)
}

/// kwinrc [MouseBindings]: the key of a title bar trigger and the value for this action, if KWin can do it there
pub fn title_binding(trigger: &str, component: &str, action: &str) -> Option<(&'static str, &'static str)> {
    if component != "kwin" {
        return None;
    }
    let (key, command) = match trigger {
        "TitleMMB" | "TitleRMB" => {
            let command = match action {
                "Window Close" => "Close",
                "Window Minimize" => "Minimize",
                "Window Maximize" => "Maximize",
                "Window Raise" => "Raise",
                "Window Lower" => "Lower",
                "Toggle Window Raise/Lower" => "Toggle raise and lower",
                "Window Operations Menu" => "Operations menu",
                _ => return None,
            };
            (if trigger == "TitleMMB" { "CommandActiveTitlebar2" } else { "CommandActiveTitlebar3" }, command)
        }
        "TitleWheel" => {
            let command = match action {
                "Increase Opacity" | "Decrease Opacity" => "Change Opacity",
                "Switch One Desktop to the Left" | "Switch One Desktop to the Right" => "Previous/Next Desktop",
                "Window Maximize" => "Maximize/Restore",
                "Toggle Window Raise/Lower" => "Raise/Lower",
                _ => return None,
            };
            ("CommandTitlebarWheel", command)
        }
        _ => return None,
    };
    Some((key, command))
}

/// a key or a mouse trigger: equal codes are the same shortcut
pub fn code(s: &str) -> Option<i32> {
    parse(s).or_else(|| mouse(s)).or_else(|| title(s))
}

/// the name of a code; codes outside the table are shown as a number
pub fn format(code: i32) -> String {
    let mut out = String::new();
    for (bit, name) in MODS {
        if code & bit != 0 {
            out.push_str(name);
            out.push('+');
        }
    }
    let key = code & !(SHIFT | CTRL | ALT | META);
    if let Some((_, n)) = SPECIAL.iter().find(|(c, _)| *c == key) {
        out.push_str(n);
    } else if (F1..F1 + 35).contains(&key) {
        out.push_str(&format!("F{}", key - F1 + 1));
    } else if let Some(c) = u32::try_from(key).ok().filter(|k| (0x21..0x7f).contains(k)).and_then(char::from_u32) {
        out.push(c);
    } else {
        out.push_str(&format!("#{key:x}"));
    }
    out
}

/// What a key press in the settings window is called. `text` is what the toolkit reports: a character of the
/// current layout, or a private code for keys without one. `None` = not something to bind (a lone modifier,
/// or a plain letter that would then be swallowed in every program).
pub fn pressed(text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Option<String> {
    let c = text.chars().next()?;
    let key: String = match c {
        '\u{10}'..='\u{18}' => return None, // modifiers on their own (a lone Meta is the caller's business)
        '\u{8}' => "Backspace".into(),
        '\t' | '\u{19}' => "Tab".into(),
        '\n' | '\r' => "Return".into(),
        '\u{1b}' => "Esc".into(),
        '\u{7f}' => "Del".into(),
        ' ' => "Space".into(),
        '\u{f700}' => "Up".into(),
        '\u{f701}' => "Down".into(),
        '\u{f702}' => "Left".into(),
        '\u{f703}' => "Right".into(),
        '\u{f704}'..='\u{f726}' => format!("F{}", c as u32 - 0xf704 + 1),
        '\u{f727}' => "Ins".into(),
        '\u{f729}' => "Home".into(),
        '\u{f72b}' => "End".into(),
        '\u{f72c}' => "PgUp".into(),
        '\u{f72d}' => "PgDown".into(),
        '\u{f72f}' => "ScrollLock".into(),
        '\u{f730}' => "Pause".into(),
        '\u{f731}' => "Print".into(),
        '\u{f735}' => "Menu".into(),
        // Ctrl may turn a letter into a control character
        '\u{1}'..='\u{1a}' if ctrl => char::from(b'A' + c as u8 - 1).to_string(),
        c => latin(c)?.to_ascii_uppercase().to_string(),
    };
    let alone = key.len() > 1 && !matches!(key.as_str(), "Space" | "Tab" | "Return" | "Backspace" | "Esc" | "Del" | "Up" | "Down" | "Left" | "Right")
        && !matches!(key.as_str(), "Home" | "End" | "PgUp" | "PgDown");
    if !(ctrl || alt || meta || alone) {
        return None;
    }
    let mut out = String::new();
    for (on, name) in [(meta, "Meta"), (ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")] {
        if on {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(&key);
    Some(out)
}

/// Two or more modifiers pressed and let go with nothing else, as "Alt+Shift"; `None` for fewer. Shift is taken for
/// the key when it is among them, then Alt: that is how Plasma writes these.
pub fn modifiers(ctrl: bool, alt: bool, shift: bool, meta: bool) -> Option<String> {
    let mut held: Vec<&str> = [(meta, "Meta"), (ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")].iter().filter(|m| m.0).map(|m| m.1).collect();
    if held.len() < 2 {
        return None;
    }
    let key = ["Shift", "Alt", "Meta"].into_iter().find(|k| held.contains(k))?;
    held.retain(|m| *m != key);
    held.push(key);
    Some(held.join("+"))
}

/// The Qt code of a media or extra key the toolkit has no name for, from its X keysym. F13..F18 of a
/// programmable keyboard arrive this way too (as Tools and Launch 5..9).
pub fn xf86(keysym: u32) -> Option<i32> {
    Some(match keysym {
        0x1008_ff04 => 0x0100_00b4,
        0x1008_ff05 => 0x0100_00b5,
        0x1008_ff06 => 0x0100_00b6,
        0x1008_ff1d => 0x0100_00cb,
        // XF86Launch0..9, A..F are Qt's Launch 2..9, A..H
        0x1008_ff40..=0x1008_ff4d => 0x0100_00a4 + (keysym - 0x1008_ff40) as i32,
        0x1008_ff4e => 0x0100_010e,
        0x1008_ff4f => 0x0100_010f,
        0x1008_ff5d => 0x0100_00d5,
        0x1008_ff81 => 0x0100_00f1,
        0x1008_ffa9 => 0x0100_0110,
        0x1008_ffb0 => 0x0100_0111,
        0x1008_ffb1 => 0x0100_0112,
        0x1008_ffb2 => 0x0100_0113,
        _ => return None,
    })
}

/// The key a character sits on in the Latin layout (shortcuts are matched there): undoes the Russian layout
/// and Shift on the digit row.
pub(crate) fn latin(c: char) -> Option<char> {
    const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
    const EN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
    let low = c.to_lowercase().next()?;
    if let Some(i) = RU.chars().position(|r| r == low) {
        return EN.chars().nth(i);
    }
    if let Some(i) = "!@#$%^&*()№".chars().position(|s| s == c) {
        return "12345678903".chars().nth(i);
    }
    c.is_ascii_graphic().then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes_round_trip() {
        // the codes KWin reports for these
        for (name, code) in [("Meta+Space", 268435488), ("Meta", 16777250), ("Alt+F1", 150994992), ("Alt+Tab", 150994945), ("Meta+W", 268435543), ("Volume Up", 16777330), ("Ctrl+Alt+Del", 218103815)] {
            assert_eq!(parse(name), Some(code), "{name}");
            assert_eq!(format(code), name);
        }
        assert_eq!(parse("Meta++"), Some(META | '+' as i32));
        assert_eq!(parse("nonsense"), None);
    }

    #[test]
    fn presses_become_names() {
        assert_eq!(pressed("у", false, false, false, true).as_deref(), Some("Meta+E"));
        assert_eq!(pressed("!", false, false, true, true).as_deref(), Some("Meta+Shift+1"));
        assert_eq!(pressed("\u{5}", true, false, false, false).as_deref(), Some("Ctrl+E"));
        assert_eq!(pressed("\u{f70f}", false, false, false, false).as_deref(), Some("F12"));
        assert_eq!(pressed("e", false, false, false, false), None, "a plain letter is not a global shortcut");
        assert_eq!(pressed("E", false, false, true, false), None);
        assert_eq!(pressed("\u{10}", false, false, true, true), None);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn extra_keys_have_names() {
        // what F13, F14 and F20 of a macro keyboard send
        for (sym, name) in [(0x1008_ff81, "Tools"), (0x1008_ff45, "Launch 7"), (0x1008_ffb2, "Microphone Mute")] {
            assert_eq!(format(xf86(sym).unwrap()), name);
        }
        for sym in 0x1008_ff00..=0x1008_ffff {
            if let Some(code) = xf86(sym) {
                assert!(!format(code).starts_with('#'), "{sym:x}");
            }
        }
    }

    #[test]
    fn parse_modifier_combinations_in_any_order() {
        let want = META | CTRL | ALT | SHIFT | 'A' as i32;
        assert_eq!(parse("Meta+Ctrl+Alt+Shift+A"), Some(want));
        assert_eq!(parse("Shift+Alt+Ctrl+Meta+A"), Some(want));
        assert_eq!(parse("Ctrl+Shift+a"), Some(CTRL | SHIFT | 'A' as i32));
    }

    #[test]
    fn parse_trims_and_is_case_insensitive_for_special() {
        assert_eq!(parse("  Meta+space "), Some(META | 0x20));
        assert_eq!(parse("esc"), Some(0x0100_0000));
        assert_eq!(parse("PGUP"), Some(0x0100_0016));
    }

    #[test]
    fn parse_function_keys() {
        assert_eq!(parse("F1"), Some(F1));
        assert_eq!(parse("F12"), Some(F1 + 11));
        assert_eq!(parse("F35"), Some(F1 + 34));
        assert_eq!(parse("Ctrl+F5"), Some(CTRL | (F1 + 4)));
        assert_eq!(parse("F0"), None);
        assert_eq!(parse("F36"), None);
        assert_eq!(parse("F"), Some(70)); // a plain letter
    }

    #[test]
    fn parse_rejects_junk() {
        for s in ["", " ", "Meta+", "Meta+Meta+", "ab", "é", "Ctrl+é", "Meta+\u{7f}", "Super+A", "meta+a"] {
            // "meta+a": modifier names are case sensitive, so this is not a key
            assert_eq!(parse(s), None, "{s:?}");
        }
    }

    #[test]
    fn parse_lone_modifier_name_is_the_meta_key() {
        assert_eq!(parse("Meta"), Some(0x0100_0022));
        assert_eq!(parse("Ctrl+Meta"), Some(CTRL | 0x0100_0022));
    }

    #[test]
    fn parse_digits_and_punctuation() {
        assert_eq!(parse("1"), Some('1' as i32));
        assert_eq!(parse("Alt+,"), Some(ALT | ',' as i32));
        assert_eq!(parse("Ctrl+`"), Some(CTRL | '`' as i32));
        assert_eq!(parse("Meta+-"), Some(META | '-' as i32));
    }

    #[test]
    fn format_unknown_codes() {
        assert_eq!(format(0), "#0");
        assert_eq!(format(0x0100_ffff), "#100ffff");
        assert_eq!(format(CTRL | 0x7f), "Ctrl+#7f");
        assert_eq!(format(0x1f), "#1f");
        for code in [0x0100_ffff, CTRL | 0x7f] {
            assert_eq!(parse(&format(code)), Some(code));
        }
    }

    #[test]
    fn format_modifier_order_is_stable() {
        assert_eq!(format(SHIFT | ALT | CTRL | META | 'X' as i32), "Meta+Ctrl+Alt+Shift+X");
    }

    #[test]
    fn format_function_keys_range() {
        assert_eq!(format(F1), "F1");
        assert_eq!(format(F1 + 34), "F35");
        assert_eq!(format(F1 + 35), format!("#{:x}", F1 + 35));
    }

    #[test]
    fn every_special_key_round_trips() {
        for (code, name) in SPECIAL {
            assert_eq!(parse(name), Some(*code), "{name}");
            assert_eq!(format(*code), *name, "{name}");
        }
    }

    #[test]
    fn special_table_has_no_duplicates() {
        for (i, (c, n)) in SPECIAL.iter().enumerate() {
            for (c2, n2) in &SPECIAL[i + 1..] {
                assert!(c != c2 && !n.eq_ignore_ascii_case(n2), "{n} / {n2}");
            }
        }
    }

    #[test]
    fn all_function_keys_round_trip() {
        for n in 1..=35 {
            let name = format!("F{n}");
            let code = parse(&name).unwrap();
            assert_eq!(super::format(code), name);
        }
    }

    #[test]
    fn printable_ascii_round_trips_uppercased() {
        for c in '!'..='~' {
            let code = parse(&c.to_string()).unwrap_or_else(|| panic!("{c}"));
            assert_eq!(code, c.to_ascii_uppercase() as i32);
            assert_eq!(format(code), c.to_ascii_uppercase().to_string());
        }
    }

    #[test]
    fn pressed_empty_text_is_none() {
        assert_eq!(pressed("", true, true, true, true), None);
    }

    #[test]
    fn two_modifiers_alone_are_a_key() {
        let name = |c, a, s, m| modifiers(c, a, s, m);
        assert_eq!(name(false, true, true, false).as_deref(), Some("Alt+Shift"));
        assert_eq!(name(true, false, true, false).as_deref(), Some("Ctrl+Shift"));
        assert_eq!(name(true, true, false, false).as_deref(), Some("Ctrl+Alt"));
        assert_eq!(name(true, false, false, true).as_deref(), Some("Ctrl+Meta"));
        assert_eq!(name(false, false, true, false), None);
        // the code Plasma stores for Alt+Shift, and back
        assert_eq!(parse("Alt+Shift"), Some(0x0900_0020));
        assert_eq!(format(0x0900_0020), "Alt+Shift");
        assert_eq!(format(parse("Ctrl+Alt").unwrap()), "Ctrl+Alt");
    }

    #[test]
    fn pressed_lone_modifiers_are_none() {
        for c in '\u{10}'..='\u{18}' {
            assert_eq!(pressed(&c.to_string(), true, true, true, true), None);
        }
    }

    #[test]
    fn pressed_special_keys() {
        assert_eq!(pressed(" ", false, false, false, true).as_deref(), Some("Meta+Space"));
        assert_eq!(pressed("\t", false, true, false, false).as_deref(), Some("Alt+Tab"));
        assert_eq!(pressed("\r", false, false, false, true).as_deref(), Some("Meta+Return"));
        assert_eq!(pressed("\n", false, false, false, true).as_deref(), Some("Meta+Return"));
        assert_eq!(pressed("\u{1b}", true, false, false, false).as_deref(), Some("Ctrl+Esc"));
        assert_eq!(pressed("\u{7f}", true, true, false, false).as_deref(), Some("Ctrl+Alt+Del"));
        assert_eq!(pressed("\u{8}", false, false, false, true).as_deref(), Some("Meta+Backspace"));
    }

    #[test]
    fn pressed_arrows_and_navigation_need_a_modifier() {
        assert_eq!(pressed("\u{f700}", false, false, false, false), None);
        assert_eq!(pressed("\u{f700}", false, false, false, true).as_deref(), Some("Meta+Up"));
        assert_eq!(pressed("\u{f701}", true, false, false, false).as_deref(), Some("Ctrl+Down"));
        assert_eq!(pressed("\u{f702}", false, true, false, false).as_deref(), Some("Alt+Left"));
        assert_eq!(pressed("\u{f703}", false, true, false, false).as_deref(), Some("Alt+Right"));
        assert_eq!(pressed("\u{f729}", false, false, false, false), None);
        assert_eq!(pressed("\u{f72b}", false, false, false, true).as_deref(), Some("Meta+End"));
        assert_eq!(pressed("\u{f72c}", false, false, true, false), None);
        assert_eq!(pressed("\u{f72d}", true, false, false, false).as_deref(), Some("Ctrl+PgDown"));
    }

    #[test]
    fn pressed_function_and_other_standalone_keys_bind_without_modifier() {
        assert_eq!(pressed("\u{f704}", false, false, false, false).as_deref(), Some("F1"));
        assert_eq!(pressed("\u{f704}", false, false, true, false).as_deref(), Some("Shift+F1"));
        assert_eq!(pressed("\u{f731}", false, false, false, false).as_deref(), Some("Print"));
        assert_eq!(pressed("\u{f727}", false, false, false, false).as_deref(), Some("Ins"));
        assert_eq!(pressed("\u{f735}", false, false, false, false).as_deref(), Some("Menu"));
        assert_eq!(pressed("\u{f730}", false, false, false, false).as_deref(), Some("Pause"));
        assert_eq!(pressed("\u{f72f}", false, false, false, false).as_deref(), Some("ScrollLock"));
    }

    #[test]
    fn pressed_modifier_order_matches_format() {
        assert_eq!(pressed("a", true, true, true, true).as_deref(), Some("Meta+Ctrl+Alt+Shift+A"));
        // the name that came out parses back
        let n = pressed("a", true, true, true, true).unwrap();
        assert_eq!(format(parse(&n).unwrap()), n);
    }

    #[test]
    fn pressed_russian_layout_maps_to_latin_key() {
        assert_eq!(pressed("й", false, false, false, true).as_deref(), Some("Meta+Q"));
        assert_eq!(pressed("Й", false, false, true, true).as_deref(), Some("Meta+Shift+Q"));
        assert_eq!(pressed("ё", false, true, false, false).as_deref(), Some("Alt+`"));
        assert_eq!(pressed("ю", false, false, false, true).as_deref(), Some("Meta+."));
        assert_eq!(pressed("х", false, false, false, true).as_deref(), Some("Meta+["));
    }

    #[test]
    fn latin_table_lengths_agree() {
        assert_eq!("йцукенгшщзхъфывапролджэячсмитьбюё".chars().count(), "qwertyuiop[]asdfghjkl;'zxcvbnm,.`".chars().count());
        for (i, r) in "йцукенгшщзхъфывапролджэячсмитьбюё".chars().enumerate() {
            assert!(latin(r).is_some(), "{r} at {i}");
        }
    }

    #[test]
    fn pressed_shifted_digit_row() {
        let digits = "1234567890";
        for (s, d) in "!@#$%^&*()".chars().zip(digits.chars()) {
            assert_eq!(pressed(&s.to_string(), false, false, true, true), Some(format!("Meta+Shift+{d}")));
        }
        assert_eq!(pressed("№", false, false, true, true).as_deref(), Some("Meta+Shift+3"));
    }

    #[test]
    fn pressed_ctrl_letter_control_chars() {
        assert_eq!(pressed("\u{1}", true, false, false, false).as_deref(), Some("Ctrl+A"));
        assert_eq!(pressed("\u{1a}", true, false, true, false).as_deref(), Some("Ctrl+Shift+Z"));
    }

    #[test]
    fn pressed_non_latin_non_russian_is_none() {
        assert_eq!(pressed("é", false, false, false, true), None);
        assert_eq!(pressed("日", true, false, false, false), None);
    }

    #[test]
    fn pressed_uses_only_first_char() {
        assert_eq!(pressed("ab", false, false, false, true).as_deref(), Some("Meta+A"));
    }

    #[test]
    fn pressed_plain_and_shift_only_keys_are_rejected() {
        for c in ["a", "1", "я", ";"] {
            assert_eq!(pressed(c, false, false, false, false), None);
            assert_eq!(pressed(c, false, false, true, false), None);
        }
        assert_eq!(pressed(" ", false, false, false, false), None);
    }
}

#[cfg(test)]
mod mouse_tests {
    use super::*;

    #[test]
    fn mouse_triggers() {
        assert_eq!(title_binding("TitleMMB", "kwin", "Window Close"), Some(("CommandActiveTitlebar2", "Close")));
        assert_eq!(title_binding("TitleWheel", "kwin", "Window Close"), None);
        assert!(code("TitleRMB").is_some() && code("TitleRMB") != code("TitleMMB"));
        assert!(mouse("Meta+Mouse4").is_some());
        assert_eq!(mouse("Alt+Shift+WheelUp"), mouse("Shift+Alt+WheelUp"));
        assert_ne!(mouse("Meta+LMB"), mouse("Alt+LMB"));
        for no in ["Mouse4", "Ctrl+LMB", "Meta+Left", "Meta+", "X+LMB"] {
            assert_eq!(mouse(no), None, "{no}");
        }
        assert_eq!(parse("Meta+LMB"), None);
        assert_eq!(code("Meta+Left"), parse("Meta+Left"));
    }
}
