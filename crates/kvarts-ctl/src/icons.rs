//! `kvarts-ctl icon --list` — the names there are to choose from (the icon picker), one a line.
//! `kvarts-ctl icon NAME…` — where the icon of each name is, as `NAME<TAB>PATH` lines (no line when there is none).
//!
//! Delegates to the shared `kvarts_config::icons` resolver so the CLI, icon picker, and `kvarts-wmd`
//! follow the exact same theme chain, case-insensitive lookup, and priority order.
use kvarts_config::icons;

pub fn run(names: &[&str]) -> i32 {
    let chain = icons::theme_chain();
    let dirs = icons::base_dirs();
    let pixmaps = icons::pixmap_dirs();
    for n in names {
        if let Some(p) = icons::find_in(n, &chain, &dirs, &pixmaps) {
            println!("{n}\t{}", p.display());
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
