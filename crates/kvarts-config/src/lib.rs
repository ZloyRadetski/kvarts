//! Kvarts configuration, in two halves:
//!
//! * **schema** — settings are *declared* in small TOML manifests (`settings.d/*.toml`). A manifest
//!   can define a page or add sections to someone else's page. The Settings app renders any schema
//!   generically, so a new option needs no UI code.
//! * **store** — values live in profiles under `~/.config/kvarts/profiles/<name>/` (nested tables,
//!   dotted keys such as `dock.margin`), with per-monitor values next to them (see `store`).
//!   Defaults come from the schema and the global theme, never from the files.
pub mod admin;
pub mod apply;
pub mod check;
pub mod desktop;
pub mod disabled;
pub mod exchange;
pub mod fswatch;
pub mod grants;
pub mod i18n;
pub mod icons;
pub mod input;
pub mod manifest;
pub mod mice;
pub mod monitors;
pub mod net;
pub mod notify_apps;
pub mod packages;
pub mod parts;
pub mod palette;
pub mod preview;
pub mod release;
pub mod rice;
pub mod rice_make;
pub mod rice_switch;
pub mod schema;
pub mod slots;
pub mod source;
pub mod state;
pub mod store;
pub mod style;
pub mod theme;
pub mod weather;

pub use rice::{Rice, Rices};
pub use schema::{Choice, Field, Group, Kind, Page, PageDef, Registry, Scope, Section, Text};
pub use slots::Slots;
pub use store::Store;
pub use style::Style;
pub use theme::{Resolved, ThemeDef, Themes};

/// UI language from the environment: `KVARTS_LANG`, `LANGUAGE` (its first entry), `LC_ALL`,
/// `LC_MESSAGES`, `LANG` — `ru_RU.UTF-8` → `ru_RU` — else "en". The `locale.lang` setting overrides
/// it: see `i18n::ui_lang`.
pub fn lang() -> String {
    for v in ["KVARTS_LANG", "LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(s) = std::env::var(v) {
            let l = s.split(':').next().unwrap_or("").split(['.', '@']).next().unwrap_or("").to_string();
            if !l.is_empty() && l != "C" && l != "POSIX" {
                return l;
            }
        }
    }
    "en".into()
}
