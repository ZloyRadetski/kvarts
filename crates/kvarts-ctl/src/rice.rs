//! `kvarts-ctl rice …`: whole looks, one folder each (docs/RICES.md).
use kvarts_config::packages::{install, remove};
use kvarts_config::{check, exchange, rice, rice_make, rice_switch, Registry, Store, Themes};
use std::path::Path;

const USAGE: &str = "usage: kvarts-ctl rice list
       kvarts-ctl rice new ID [--from RICE]     an empty rice of your own, on top of RICE
       kvarts-ctl rice save ID [--name NAME] [--wallpaper]  keep the look in use as a rice
       kvarts-ctl rice show                     a window with every part in every state
       kvarts-ctl rice preview                  take the picture of your rice in use for the gallery
       kvarts-ctl rice pack ID [OUT]            check it and put it into an archive for others
       kvarts-ctl rice use ID [--take]          choose a rice; --take puts away your own settings that cover it
       kvarts-ctl rice install PATH|URL [--yes]  a folder, an archive or a git address
       kvarts-ctl rice update ID [--yes]         the newest version from git
       kvarts-ctl rice rollback ID               the version before the last update
       kvarts-ctl rice remove ID [--yes]
       kvarts-ctl rice check DIR                 what is wrong in a rice, with file and line";

pub fn run(args: &[&str]) -> i32 {
    let flag = |f: &str| args.contains(&f);
    let (mut pos, mut from, mut name) = (vec![], None, None);
    let mut rest = args.iter().copied();
    while let Some(a) = rest.next() {
        match a {
            "--from" => from = Some(rest.next().unwrap_or_default()),
            "--name" => name = Some(rest.next().unwrap_or_default()),
            _ if a.starts_with("--") => {}
            _ => pos.push(a),
        }
    }
    let done = match pos.as_slice() {
        ["list"] => {
            list();
            Ok(0)
        }
        ["use", id] => choose(id, flag("--take")),
        ["new", id] => rice_make::new(id, from).map(|dir| {
            println!("made: {}", dir.display());
            println!("choose it with: kvarts-ctl rice use {id}");
            println!("then edit its files, a change shows at once; `kvarts-ctl rice check {}` says what is wrong", dir.display());
            0
        }),
        ["save", id] => keep(id, name.unwrap_or(id), flag("--wallpaper")),
        ["show"] => rice_make::showcase().and_then(|mut c| Ok(c.spawn()?)).map(|_| 0),
        ["preview"] => rice_make::shoot(&rice_switch::chosen(&Store::load())).map(|p| {
            println!("{}", p.display());
            0
        }),
        ["pack", id] => pack(id, None),
        ["pack", id, out] => pack(id, Some(Path::new(out))),
        ["install", from] => add(from, flag("--yes")),
        ["update", id] => exchange::update_git("rices", id, flag("--yes")).map(|u| {
            println!("{id}: {}", if u.changed { "updated" } else { "up to date" });
            0
        }),
        ["rollback", id] => rice::rollback(id).map(|_| {
            println!("{id}: the previous version is back");
            0
        }),
        ["remove", id] => delete(id, flag("--yes")),
        ["check", dir] => {
            let found = check::rice(Path::new(dir));
            for f in &found {
                println!("{f}");
            }
            if found.is_empty() {
                println!("{dir}: ok");
            }
            Ok(i32::from(!found.is_empty()))
        }
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    done.unwrap_or_else(|e| {
        if !crate::pkg::print_consent(&e) {
            eprintln!("kvarts-ctl rice: {e:#}");
        }
        1
    })
}

fn list() {
    let (rices, now, lang) = (rice::Rices::load(), rice_switch::chosen(&Store::load()), kvarts_config::lang());
    let reg = Registry::load();
    for r in &rices.list {
        println!("{} {}\t{}\t{}", if r.id == now { "*" } else { " " }, r.id, r.name(&lang), r.manifest.version);
        // a rice of Kvarts itself is as it should be
        let said = if r.builtin { r.problems.clone() } else { check::rice_said(&r.dir, &reg) };
        for p in said {
            println!("    {p}");
        }
    }
}

fn choose(id: &str, take: bool) -> anyhow::Result<i32> {
    let (reg, themes, mut st) = (Registry::load(), Themes::load(), Store::load());
    if themes.rices.get(id).is_none() && id != rice::DEFAULT_RICE {
        anyhow::bail!("there is no rice \"{id}\"");
    }
    let own = rice_switch::covering(&st, &reg, &themes, id);
    // a picture the user chose is theirs, not a part of a look
    let keys: Vec<String> = own.iter().filter(|o| take && o.field() != "wallpaper.path").map(|o| o.key.clone()).collect();
    let back = rice_switch::switch(&mut st, &reg, id, &keys)?;
    st.save()?;
    rice_switch::forget_kept(&st, id);
    println!("{id}: in use");
    for k in &back {
        println!("  yours again: {k}");
    }
    for k in &keys {
        println!("  put away until you come back: {k}");
    }
    for o in own.iter().filter(|o| !keys.contains(&o.key)) {
        println!("  yours stays: {} = {}{}", o.key, o.mine, if o.theirs.is_null() { String::new() } else { format!(" (the rice has {})", o.theirs) });
    }
    Ok(0)
}

fn keep(id: &str, name: &str, wallpaper: bool) -> anyhow::Result<i32> {
    let saved = rice_make::save(id, name, wallpaper, &Registry::load(), &Themes::load(), &Store::load())?;
    println!("saved: {}", saved.dir.display());
    for l in saved.left {
        println!("  not taken: {l}");
    }
    match rice_make::shoot(id) {
        Ok(p) => println!("  picture: {}", p.display()),
        Err(e) => println!("  no picture: {e:#}"),
    }
    println!("give it to others with: kvarts-ctl rice pack {id}");
    Ok(0)
}

fn pack(id: &str, out: Option<&Path>) -> anyhow::Result<i32> {
    let made = rice_make::pack(id, out, &Registry::load())?;
    println!("{}", made.display());
    println!("others install it with: kvarts-ctl rice install {}", made.display());
    Ok(0)
}

fn add(from: &str, yes: bool) -> anyhow::Result<i32> {
    let ids = if Path::new(from).exists() { install("rices", Path::new(from), yes)? } else { vec![exchange::install_git(from, Some("rices"), yes)?.id] };
    for id in ids {
        println!("{id}: installed; choose it with: kvarts-ctl rice use {id}");
    }
    Ok(0)
}

fn delete(id: &str, yes: bool) -> anyhow::Result<i32> {
    let used = rice_switch::used_in(&kvarts_config::store::config_dir(), id);
    if !used.is_empty() && !yes {
        eprintln!("{id} is in use; --yes removes it, and the standard look takes its place:");
        for (profile, key) in used {
            eprintln!("  profile {profile}: {key}");
        }
        return Ok(1);
    }
    remove("rices", id)?;
    println!("{id}: removed");
    Ok(0)
}
