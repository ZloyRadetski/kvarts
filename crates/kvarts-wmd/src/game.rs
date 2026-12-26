//! Is this window a game? `Window::game`, for whatever wants to behave differently while one runs.
use kvarts_proto::Window;
use std::path::PathBuf;

/// what starts games is not a game, whatever its menu category says
const LAUNCHERS: [&str; 9] = ["steam", "steamwebhelper", "lutris", "heroic", "bottles", "prismlauncher", "minigalaxy", "itch", "gamescope"];

fn launcher(app: &str) -> bool {
    let app = app.to_lowercase();
    LAUNCHERS.iter().any(|l| app == *l || app.rsplit('.').next() == Some(l))
}

/// Steam gives every game (and nothing else) its number, also to what the game starts
fn steam(environ: &[u8]) -> bool {
    environ.split(|b| *b == 0).any(|e| [&b"SteamAppId="[..], b"SteamGameId="].iter().any(|k| e.strip_prefix(*k).is_some_and(|v| !v.is_empty() && v != b"0")))
}

/// run by Wine, Lutris or Heroic: often a game, but also any other Windows program
fn wine(environ: &[u8]) -> bool {
    environ.split(|b| *b == 0).any(|e| [&b"WINEPREFIX="[..], b"LUTRIS_GAME_UUID=", b"HEROIC_APP_NAME="].iter().any(|k| e.starts_with(k)))
}

fn desktop_says_game(app: &str) -> bool {
    if app.is_empty() || app.contains('/') {
        return false;
    }
    let mut dirs: Vec<PathBuf> = vec![std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::dirs_home().join(".local/share"))];
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(system.split(':').map(PathBuf::from));
    let Some(text) = dirs.iter().find_map(|d| std::fs::read_to_string(d.join("applications").join(format!("{app}.desktop"))).ok()) else { return false };
    text.lines().find_map(|l| l.strip_prefix("Categories=")).is_some_and(|c| c.split(';').any(|c| c == "Game"))
}

/// `before`: the same window as it was known until now. A game stays one, so its files are read once; a window that
/// only looks like a game becomes one when it fills the screen.
pub fn is(w: &Window, before: Option<&Window>) -> bool {
    if let Some(b) = before.filter(|b| b.pid == w.pid && b.app == w.app) {
        if b.game || b.fullscreen == w.fullscreen {
            return b.game;
        }
    }
    if launcher(&w.app) || launcher(&w.wm_class) {
        return false;
    }
    if w.app.starts_with("steam_app_") || w.wm_class.starts_with("steam_app_") {
        return true;
    }
    let environ = std::fs::read(format!("/proc/{}/environ", w.pid)).unwrap_or_default();
    steam(&environ) || w.fullscreen && (wine(&environ) || w.app.ends_with(".exe") || desktop_says_game(&w.app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_and_what_starts_them() {
        let w = |app: &str, fullscreen| Window { app: app.into(), fullscreen, ..Default::default() };
        assert!(is(&w("steam_app_730", false), None));
        assert!(!is(&w("steam", true), None));
        assert!(!is(&w("net.lutris.Lutris", true), None));
        assert!(!is(&w("notepad.exe", false), None));
        assert!(is(&w("game.exe", true), None));
        // left the full screen for a moment: still the same game
        assert!(is(&w("game.exe", false), Some(&Window { game: true, ..w("game.exe", true) })));
        assert!(is(&w("game.exe", true), Some(&w("game.exe", false))));
    }

    #[test]
    fn steam_marks_its_games() {
        assert!(steam(b"HOME=/x\0SteamAppId=730\0"));
        assert!(!steam(b"SteamAppId=0\0SteamGameId=\0"));
        assert!(wine(b"A=1\0WINEPREFIX=/x"));
    }
}
