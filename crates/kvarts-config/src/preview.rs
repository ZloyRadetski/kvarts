//! Which settings may be shown on the shell while they are still being edited (kvarts-proto's `ConfigPreview`):
//! only those the shell itself draws from and that are cheap and harmless to change many times a second.
use crate::{Kind, Registry};

/// not previewed though a field may look harmless: picks of packages and the language, what reaches the network
/// or the keys, a slideshow that would start cycling, depth that is computed (and may download its model)
const DENIED_PREFIXES: [&str; 6] = ["slot.", "locale.", "proxy.", "keys.", "wifi.", "bluetooth."];
const DENIED: [&str; 9] = ["rice.name", "theme.name", "theme.export_name", "wallpaper.folder", "wallpaper.slideshow", "wallpaper.interval", "wallpaper.shuffle", "desktop.depth", "desktop.depth_model"];
/// these have an `apply` command, but the shell reads them itself too
const SHELL_READS: [&str; 3] = ["anim.enabled", "anim.scale", "general.less_motion"];

/// an edit of a theme colour, font or shape on top of the chosen theme
pub fn theme_override(key: &str) -> bool {
    ["theme.colors.", "theme.fonts.", "theme.shape."].iter().any(|p| key.starts_with(p))
}

/// may `key` be previewed? A key `reg` does not know (a package installed since it was read) may
pub fn allowed(reg: &Registry, key: &str) -> bool {
    if DENIED.contains(&key) || DENIED_PREFIXES.iter().any(|p| key.starts_with(p)) {
        return false;
    }
    if theme_override(key) {
        return true;
    }
    reg.field(key).is_none_or(|f| {
        let plain = matches!(f.kind, Kind::Toggle | Kind::Choice | Kind::Text | Kind::Number | Kind::Slider | Kind::Color | Kind::Binds | Kind::Buttons | Kind::Parts);
        plain && !f.transient && f.live.is_none() && f.browse.is_none() && (f.apply.is_none() || SHELL_READS.contains(&key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_shell_draws_is_previewed_and_the_rest_is_not() {
        let reg = Registry::load_from(&[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../settings")]);
        for key in ["theme.colors.accent", "theme.shape.radius", "theme.fonts.ui", "desktop.widget_shadow", "general.clock24", "anim.scale", "anim.enabled"] {
            assert!(allowed(&reg, key), "{key}");
        }
        for key in ["theme.name", "slot.panel", "locale.lang", "proxy.http.password", "mouse.speed", "sound.volume", "keyboard.rate", "look.cursor_size", "wallpaper.path", "wallpaper.folder", "desktop.depth", "desktop.widgets", "display.layout", "wifi.password", "keys.launcher"] {
            assert!(!allowed(&reg, key), "{key}");
        }
    }
}
