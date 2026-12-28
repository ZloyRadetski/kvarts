//! `kvarts-ctl icon --list` — the names there are to choose from (the icon picker), one a line.
//! `kvarts-ctl icon NAME…` — where the icon of each name is, as `NAME<TAB>PATH` lines (no line when there is none).
//!
//! Delegates to the shared `kvarts_config::icons` resolver so the CLI, icon picker, and `kvarts-wmd`
//! follow the exact same theme chain, case-insensitive lookup, and priority order.
use kvarts_config::icons;

/// "app:ID" asks for the icon of an application, by the id of its entry or the class of its windows.
/// `stamp`: a third column that changes when the picture does
pub fn run(names: &[&str], stamp: bool) -> i32 {
    let chain = icons::theme_chain();
    let dirs = icons::base_dirs();
    let pixmaps = icons::pixmap_dirs();
    let mut entries = None;
    for n in names {
        let icon = match n.strip_prefix("app:") {
            Some(app) => entries.get_or_insert_with(icons::DesktopIndex::load).lookup(app).map(|d| d.icon.clone()),
            None => Some(n.to_string()),
        };
        if let Some(p) = icon.and_then(|i| icons::find_in(&i, &chain, &dirs, &pixmaps)) {
            if stamp {
                println!("{n}\t{}\t{}", p.display(), icons::stamp(&p));
            } else {
                println!("{n}\t{}", p.display());
            }
        }
    }
    0
}

pub fn list() -> i32 {
    let names = icons::list();
    let mut out = std::io::stdout().lock();
    for n in names {
        if std::io::Write::write_all(&mut out, format!("{n}\n").as_bytes()).is_err() {
            break;
        }
    }
    0
}
