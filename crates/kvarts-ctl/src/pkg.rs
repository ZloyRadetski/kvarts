//! `kvarts-ctl pkg` and `kvarts-ctl profile` subcommands (docs/ARCHITECTURE.md §10).
use kvarts_config::exchange::{self, Lockfile};
use kvarts_config::manifest;
use kvarts_config::packages::NeedsConsent;
use std::path::Path;

pub fn print_consent(err: &anyhow::Error) -> bool {
    let Some(c) = err.downcast_ref::<NeedsConsent>() else {
        return false;
    };
    let lang = kvarts_config::lang();
    eprintln!("Permission approval required (re-run with --yes to accept):");
    for line in manifest::consent_text(&c.0, &lang).lines() {
        eprintln!("  {line}");
    }
    true
}

pub fn pkg(args: &[&str]) -> i32 {
    let yes = args.contains(&"--yes") || args.contains(&"-y");
    let pos: Vec<&str> = args.iter().copied().filter(|a| *a != "--yes" && *a != "-y").collect();
    match pos.as_slice() {
        // the folder of a package that can run, also one that a rice brought: what the scripts ask instead of looking themselves
        ["where", kind, id] => match kvarts_config::packages::find(kind, id) {
            Some(dir) => {
                println!("{}", dir.display());
                0
            }
            None => 1,
        },
        ["list"] => {
            let lock = Lockfile::load();
            if lock.packages.is_empty() {
                println!("No git packages recorded in {}", exchange::lockfile_path().display());
            } else {
                for p in &lock.packages {
                    let short: String = p.commit.chars().take(8).collect();
                    println!("{}/{}\t{}\t{}\t{}", p.kind, p.id, p.version, short, p.source);
                }
            }
            0
        }
        ["install", source] | ["install", source, _] => {
            let kind = pos.get(2).copied();
            match exchange::install_git(source, kind, yes) {
                Ok(r) => {
                    println!("Installed {}/{} {} ({})", r.kind, r.id, r.version, &r.commit[..r.commit.len().min(8)]);
                    0
                }
                Err(e) => {
                    if !print_consent(&e) {
                        eprintln!("kvarts-ctl pkg install: {e:#}");
                    }
                    1
                }
            }
        }
        ["update"] => {
            let lock = Lockfile::load();
            let mut rc = 0;
            for p in lock.packages {
                match exchange::update_git(&p.kind, &p.id, yes) {
                    Ok(u) if u.changed => println!("Updated {}/{}: {} -> {}", u.kind, u.id, &u.old_commit[..8.min(u.old_commit.len())], &u.new_commit[..8.min(u.new_commit.len())]),
                    Ok(u) => println!("Up to date: {}/{}", u.kind, u.id),
                    Err(e) => {
                        if !print_consent(&e) {
                            eprintln!("kvarts-ctl pkg update {}/{}: {e:#}", p.kind, p.id);
                        }
                        rc = 1;
                    }
                }
            }
            rc
        }
        ["update", kind, id] => match exchange::update_git(kind, id, yes) {
            Ok(u) if u.changed => {
                println!("Updated {}/{}: {} -> {}", u.kind, u.id, &u.old_commit[..8.min(u.old_commit.len())], &u.new_commit[..8.min(u.new_commit.len())]);
                0
            }
            Ok(u) => {
                println!("Up to date: {}/{}", u.kind, u.id);
                0
            }
            Err(e) => {
                if !print_consent(&e) {
                    eprintln!("kvarts-ctl pkg update: {e:#}");
                }
                1
            }
        },
        ["rollback", kind, id] => match exchange::rollback_git(kind, id) {
            Ok(u) => {
                println!("Rolled back {}/{}: {} -> {}", u.kind, u.id, &u.old_commit[..8.min(u.old_commit.len())], &u.new_commit[..8.min(u.new_commit.len())]);
                0
            }
            Err(e) => {
                eprintln!("kvarts-ctl pkg rollback: {e:#}");
                1
            }
        },
        ["catalog", "sync", url] => match exchange::sync_catalog(url) {
            Ok(cat) => {
                println!("Synced catalog {:?}: {} package(s)", cat.catalog.name, cat.packages.len());
                0
            }
            Err(e) => {
                eprintln!("kvarts-ctl pkg catalog sync: {e:#}");
                1
            }
        },
        ["catalog"] | ["catalog", "list"] => match exchange::load_catalog() {
            Some(cat) => {
                if !cat.catalog.name.is_empty() {
                    println!("Catalog: {}", cat.catalog.name);
                }
                for p in &cat.packages {
                    println!("{}/{}\t{}\t{}\t{}", p.slot, p.id, p.version, p.name, p.source);
                }
                0
            }
            None => {
                eprintln!("No catalog synced yet. Run: kvarts-ctl pkg catalog sync <git-url>");
                1
            }
        },
        _ => {
            eprintln!("usage: kvarts-ctl pkg list | install <git-url> [kind] [--yes] | update [kind id] [--yes] | rollback <kind> <id> | catalog [sync <git-url> | list]");
            2
        }
    }
}

pub fn profile(args: &[&str]) -> i32 {
    let yes = args.contains(&"--yes") || args.contains(&"-y");
    let mut name: Option<&str> = None;
    let mut pos = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--yes" | "-y" => {}
            "--name" if i + 1 < args.len() => {
                i += 1;
                name = Some(args[i]);
            }
            a => pos.push(a),
        }
        i += 1;
    }
    match pos.as_slice() {
        ["export", prof, dir] => match exchange::export_profile(prof, Path::new(dir)) {
            Ok(()) => {
                println!("Exported profile {prof:?} to {dir}");
                0
            }
            Err(e) => {
                eprintln!("kvarts-ctl profile export: {e:#}");
                1
            }
        },
        ["import", dir] => match exchange::import_profile(Path::new(dir), name, yes) {
            Ok(r) => {
                println!("Imported profile {:?}", r.profile);
                for p in &r.installed {
                    println!("  installed: {p}");
                }
                for p in &r.skipped {
                    println!("  already present: {p}");
                }
                for e in &r.errors {
                    eprintln!("  error: {e}");
                }
                i32::from(!r.errors.is_empty())
            }
            Err(e) => {
                eprintln!("kvarts-ctl profile import: {e:#}");
                1
            }
        },
        _ => {
            eprintln!("usage: kvarts-ctl profile export <name> <dir> | import <dir> [--name <new>] [--yes]");
            2
        }
    }
}
