//! Rices a person makes: an empty one to write (`new`), the look on the screen kept as one (`save`), and one folder put
//! into an archive for other people (`pack`). The guide for authors is docs/RICE-GUIDE.md.

use crate::i18n::{fill, tr, tr_noop};
use crate::{rice, schema::Kind, Registry, Slots, Store, Themes};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

fn say(msg: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(&tr(msg), args)
}

/// An id made of what a person typed as a name.
pub fn id_of(name: &str) -> String {
    let id: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect();
    id.trim_matches(['-', '_']).to_string()
}

/// Where the rice `id` is to be made; refused when the name cannot be one or is taken.
fn free(id: &str) -> Result<PathBuf> {
    ensure!(!id.is_empty() && id == id_of(id), say(tr_noop("\"{id}\" cannot be the name of a rice: small letters, digits, - and _"), &[("id", &id)]));
    let taken = id == rice::DEFAULT_RICE || crate::packages::roots("rices").iter().any(|(d, _)| d.join(id).symlink_metadata().is_ok());
    ensure!(!taken, say(tr_noop("there is already a rice \"{id}\""), &[("id", &id)]));
    Ok(crate::packages::user_dir("rices").join(id))
}

fn quoted(s: &str) -> String {
    toml::Value::String(s.into()).to_string()
}

fn manifest(id: &str, name: &str, rest: &str) -> String {
    format!(
        "# A rice of Kvarts. docs/RICE-GUIDE.md says what every file may hold; `kvarts-ctl rice check <this folder>` what is wrong.\n\
         id = {}\nname = {}\nversion = \"0.1.0\"\napi = 1\nkind = \"rice\"\n{rest}",
        quoted(id),
        quoted(name)
    )
}

// lines that start with `#` and no space are examples: take the `#` away to use one
const SETTINGS_HEAD: &str = "# Values of settings, as the Settings app would write them. A person's own choice lies over them.\n";
const STYLE_HEAD: &str = "# How the parts look: sizes, materials, buttons, sliders. docs/RICE-GUIDE.md lists every key.\n";

/// Make an empty rice, on top of `from`; returns its folder. It can be chosen at once.
pub fn new(id: &str, from: Option<&str>) -> Result<PathBuf> {
    let dir = free(id)?;
    let (mut extends, mut theme) = (String::new(), crate::theme::DEFAULT_THEME.to_string());
    if let Some(from) = from.filter(|f| *f != rice::DEFAULT_RICE) {
        let rices = crate::Rices::load();
        let base = rices.get(from).with_context(|| say(tr_noop("there is no rice \"{id}\""), &[("id", &from)]))?;
        extends = format!("# the rice this one builds on: its settings and style come first, yours lie over them\nextends = {}\n", quoted(from));
        if let Some(t) = base.settings.get("theme.name").and_then(Json::as_str) {
            theme = t.into();
        }
    }
    let rest = format!("{extends}\n# which package each place of the desktop uses, instead of the standard one\n#[slots]\n#panel = \"kvarts\"\n");
    write(
        &dir,
        &[
            (crate::manifest::FILE, manifest(id, id, &rest)),
            ("theme.toml", format!("# Colours, fonts and shape. What is not written here comes from the theme named in `extends`.\n[theme]\nextends = {}\n\n#[colors]\n#accent = \"#7fb4ff\"\n\n#[shape]\n#radius = 14\n", quoted(&theme))),
            ("settings.toml", format!("{SETTINGS_HEAD}\n#[anim]\n#scale = 1.2\n")),
            (crate::style::FILE, format!("{STYLE_HEAD}\n#[size]\n#row = 44\n\n#[part.button]\n#radius = 50\n")),
        ],
    )?;
    std::fs::create_dir(dir.join("wallpapers"))?;
    Ok(dir)
}

fn write(dir: &Path, files: &[(&str, String)]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// May `save` take this setting along? Only what is about the look and tells nothing about its owner: no free text (but
/// the names of fonts), no lists of programs, screens or files.
fn taken_along(f: &crate::Field) -> bool {
    const TEXTS: [&str; 2] = ["look.app_font", "look.app_mono"];
    // in [slots], in theme.toml, or about the owner's own files and widgets
    const ELSEWHERE: [&str; 7] = ["slot.", "theme.colors.", "theme.fonts.", "theme.shape.", "theme.name", "desktop.widgets", "wallpaper."];
    let kind = match f.kind {
        Kind::Toggle | Kind::Slider | Kind::Number | Kind::Color | Kind::Font | Kind::Buttons | Kind::Parts | Kind::Packages => true,
        Kind::Choice => !matches!(f.source.as_deref(), Some("outputs" | "apps" | "locales")),
        Kind::Text => TEXTS.contains(&f.key.as_str()),
        _ => false,
    };
    kind && rice::may_set(&f.key) && !f.transient && f.state.is_none() && f.live.is_none() && !ELSEWHERE.iter().any(|p| f.key.starts_with(p))
}

/// a path says where somebody keeps their files
fn private(v: &Json) -> bool {
    match v {
        Json::String(s) => s.contains('/') || s.starts_with('~'),
        Json::Array(a) => a.iter().any(private),
        Json::Object(o) => o.values().any(private),
        _ => false,
    }
}

fn same(a: &Json, b: &Json) -> bool {
    a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| a == b)
}

fn toml_lines(values: impl IntoIterator<Item = (String, Json)>) -> String {
    values.into_iter().filter_map(|(k, v)| toml::Value::try_from(v).ok().map(|v| format!("{k} = {v}\n"))).collect()
}

/// every file of the copied package that names its settings (`launchers.old.width`) names the new ones
fn rename_in(dir: &Path, old: &str, new: &str) -> Result<()> {
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if p.is_dir() {
            rename_in(&p, old, new)?;
        } else if p.extension().is_some_and(|x| ["toml", "qml", "js", "mjs", "po", "pot"].iter().any(|k| x == *k)) {
            if let Ok(text) = std::fs::read_to_string(&p) {
                if text.contains(old) {
                    std::fs::write(&p, text.replace(old, new))?;
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn strip_hidden(dir: &Path) -> Result<()> {
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            crate::packages::remove_path(&p)?;
        } else if p.is_dir() {
            strip_hidden(&p)?;
        }
    }
    Ok(())
}

/// Copy the package in `from` into the rice as `<rice>-<id>`; returns that name.
fn bring(rice_dir: &Path, rice_id: &str, kind: &str, id: &str, from: &Path) -> Result<String> {
    let new = if rice::owns(rice_id, id) { id.to_string() } else { format!("{rice_id}-{id}") };
    let parent = rice_dir.join("packages").join(kind);
    std::fs::create_dir_all(&parent)?;
    let to = parent.join(&new);
    crate::packages::copy_tree_plain(from, &to, 0)?;
    strip_hidden(&to)?;
    let manifest = to.join(crate::manifest::FILE);
    let text = std::fs::read_to_string(&manifest)?;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    // the first `id =` is the package's: keys above any table come first
    if let Some(l) = lines.iter_mut().find(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == "id")) {
        *l = format!("id = {}", quoted(&new));
    }
    std::fs::write(&manifest, lines.join("\n") + "\n")?;
    rename_in(&to, &format!("{kind}.{id}."), &format!("{kind}.{new}."))?;
    Ok(new)
}

pub struct Saved {
    pub dir: PathBuf,
    /// what of the look could not be taken along
    pub left: Vec<String>,
}

/// Keep the look in use as the rice `id`, shown as `name`: the packages of the slots (those that do not come with Kvarts are
/// copied into it), the colours, the style and the look settings; the wallpaper only when asked. `look` reads the
/// user's settings, unsaved ones included for the Settings app.
pub fn save(id: &str, name: &str, wallpaper: bool, reg: &Registry, themes: &Themes, store: &Store) -> Result<Saved> {
    let dir = free(id)?;
    let tmp = dir.with_file_name(format!("{id}.new"));
    crate::packages::remove_path(&tmp)?;
    std::fs::create_dir_all(&tmp)?;
    let done = fill_rice(&tmp, id, name, wallpaper, reg, themes, store).and_then(|left| {
        std::fs::rename(&tmp, &dir)?;
        Ok(Saved { dir: dir.clone(), left })
    });
    if done.is_err() {
        let _ = crate::packages::remove_path(&tmp);
    }
    done
}

fn fill_rice(dir: &Path, id: &str, name: &str, wallpaper: bool, reg: &Registry, themes: &Themes, store: &Store) -> Result<Vec<String>> {
    let now = |k: &str| store.effective(reg, themes, k);
    // what the new rice gives without a word: the standard one
    let standard = |k: &str| {
        let lookup = |q: &str| (q == "rice.name").then(|| Json::from(rice::DEFAULT_RICE));
        themes.default_of(&lookup, k).or_else(|| reg.field(k).map(Registry::default_of))
    };
    let mut left = vec![];
    let user = |kind: &str| crate::packages::user_dir(kind);
    // does it come with Kvarts? one of the user's own, or of a rice, does not
    let brought = |kind: &str, package: &str| {
        let found = crate::packages::list(kind).into_iter().find(|(i, ..)| i == package);
        found.filter(|(_, path, builtin)| !builtin || path.starts_with(user(kind)) || path.components().any(|c| c.as_os_str() == "rices")).map(|(_, path, _)| path)
    };
    let mut slots = String::new();
    for s in &Slots::load().list {
        let key = s.key();
        if key.contains('{') || s.instances == crate::slots::Instances::Many || key != format!("slot.{}", s.id) {
            continue;
        }
        let Some(package) = now(&key).and_then(|v| v.as_str().map(str::to_owned)) else { continue };
        if standard(&key).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| s.default.clone()) == package {
            continue;
        }
        let package = match brought(&s.kind, &package) {
            _ if rice::NO_CHOICE_SLOTS.contains(&s.id.as_str()) => continue,
            Some(_) if rice::NO_CODE_KINDS.contains(&s.kind.as_str()) => {
                left.push(say(tr_noop("{kind}/{id}: a rice cannot bring a package of this kind"), &[("kind", &s.kind), ("id", &package)]));
                continue;
            }
            Some(path) => bring(dir, id, &s.kind, &package, &path)?,
            None => package,
        };
        slots += &format!("{} = {}\n", s.id, quoted(&package));
    }

    let mut settings = vec![];
    for f in reg.fields().filter(|f| taken_along(f)) {
        let Some(mut v) = now(&f.key) else { continue };
        if standard(&f.key).is_some_and(|b| same(&b, &v)) || private(&v) || settings.iter().any(|(k, _)| *k == f.key) {
            continue;
        }
        // an animation package of the user's own goes along
        if let Some(a) = v.as_str().filter(|_| f.key.starts_with("anim.")) {
            if let Some(path) = brought("animations", a) {
                v = bring(dir, id, "animations", a, &path)?.into();
            }
        }
        settings.push((f.key.clone(), v));
    }
    // settings of a package that was copied go by its new name
    for (kind, package) in packages_in(dir) {
        if let Some(old) = package.strip_prefix(&format!("{id}-")) {
            let (from, to) = (format!("{kind}.{old}."), format!("{kind}.{package}."));
            for (k, _) in &mut settings {
                if let Some(rest) = k.strip_prefix(&from) {
                    *k = format!("{to}{rest}");
                }
            }
        }
    }
    settings.sort_by(|a, b| a.0.cmp(&b.0));

    let mut picture = String::new();
    if wallpaper {
        let path = now("wallpaper.path").and_then(|v| v.as_str().map(PathBuf::from)).filter(|p| crate::packages::is_image(p) && p.is_file());
        match path.as_deref().and_then(|p| Some((p, p.extension()?.to_str()?.to_lowercase()))) {
            // not under its own name, which may say something
            Some((from, ext)) => {
                std::fs::create_dir(dir.join("wallpapers"))?;
                picture = format!("wallpaper.{ext}");
                std::fs::copy(from, dir.join("wallpapers").join(&picture))?;
            }
            None => left.push(tr(tr_noop("the wallpaper: there is no picture file to take"))),
        }
    }

    let lookup = |k: &str| store.look(k);
    let mut look = themes.resolve(store);
    look.fonts.retain(|_, v| !v.contains('/'));
    let variant = themes.get(&look.id).meta.variant.clone().map(|v| format!("variant = {}\n", quoted(&v))).unwrap_or_default();
    let head = format!("[theme]\nextends = {}\n{variant}", quoted(crate::theme::DEFAULT_THEME));

    let mut style = themes.rices.chosen(&lookup).filter(|r| r.id != rice::DEFAULT_RICE).map(|r| r.style.clone()).unwrap_or_default();
    let files = |k: &str| matches!(crate::style::kind_of(k), Some(crate::style::Kind::Picture | crate::style::Kind::Code));
    let own: crate::style::Layer = crate::style::keys().filter(|k| !files(k)).filter_map(|k| store.get(&format!("style.{k}")).map(|v| (k, v))).collect();
    crate::style::over(&mut style, &own);
    bring_parts(dir, &mut style)?;

    let mut rest = String::new();
    if !picture.is_empty() {
        rest += &format!("wallpaper = {}\n", quoted(&picture));
    }
    if !slots.is_empty() {
        rest += &format!("\n[slots]\n{slots}");
    }
    write(
        dir,
        &[
            (crate::manifest::FILE, manifest(id, name, &rest)),
            ("theme.toml", crate::theme::file_text(&head, &look, &[])),
            ("settings.toml", format!("{SETTINGS_HEAD}{}", toml_lines(settings))),
            (crate::style::FILE, format!("{STYLE_HEAD}{}", toml_lines(style))),
        ],
    )?;
    Ok(left)
}

/// Take `preview.png` of the user's rice `id`, which has to be the look on the screen now. The showcase draws it
/// (`shell/showcase/Preview.qml`): the parts and the wallpaper of the rice, never the user's own picture. Needs a screen.
pub fn shoot(id: &str) -> Result<PathBuf> {
    let dir = crate::packages::user_dir("rices").join(id);
    if !rice::is_rice(&dir) {
        bail!("there is no rice \"{id}\" of your own");
    }
    let of_rice = rice::Rice::read(&dir, &Slots::load()).and_then(|r| r.settings.get("wallpaper.path").and_then(|v| v.as_str().map(PathBuf::from)));
    let made = of_rice.filter(|p| p.starts_with(&dir)).unwrap_or_default();
    // the program that draws it does not write into the rice itself
    let place = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).context("no XDG_RUNTIME_DIR")?;
    let shot = place.join(format!("kvarts-preview-{}.png", std::process::id()));
    let mut run = showcase()?;
    let mut run = run.env("KVARTS_SHOWCASE_SHOT", &shot).env("KVARTS_SHOWCASE_PICTURE", made).spawn().context("quickshell")?;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while run.try_wait()?.is_none() {
        if std::time::Instant::now() > end {
            let _ = run.kill();
            let _ = run.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if !shot.is_file() {
        bail!("the showcase drew no picture");
    }
    let (new, to) = (dir.join("preview.png.new"), dir.join("preview.png"));
    let done = std::fs::copy(&shot, &new).and_then(|_| std::fs::rename(&new, &to));
    let _ = std::fs::remove_file(&shot);
    done?;
    Ok(to)
}

/// the window with every control in every state, `shell/showcase`
pub fn showcase() -> Result<std::process::Command> {
    let near = |d: PathBuf| d.join("showcase/shell.qml").is_file().then_some(d);
    let tree = std::env::var_os("KVARTS_ROOT").map(|r| PathBuf::from(r).join("shell"));
    let home = [crate::packages::data_home().join("kvarts"), PathBuf::from("/usr/share/kvarts")];
    let dir = tree.into_iter().chain(home).find_map(near).context("the showcase is not installed")?;
    let mut c = std::process::Command::new("quickshell");
    c.arg("-p").arg(dir.join("showcase/shell.qml")).env("QML_IMPORT_PATH", dir.join("qml"));
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    Ok(c)
}

/// The pictures and the code the style names go into the new rice, and the style names them there. A `parts` folder goes
/// whole (its code may import what lies beside it); two of the same name, from a chain of rices, lie side by side.
fn bring_parts(dir: &Path, style: &mut crate::style::Layer) -> Result<()> {
    use crate::style::Kind;
    let mut brought: Vec<PathBuf> = vec![];
    for (k, v) in style.iter_mut() {
        let files = matches!(crate::style::kind_of(k), Some(Kind::Picture | Kind::Code));
        let Some(from) = v.as_str().filter(|v| files && !v.is_empty()).map(PathBuf::from) else { continue };
        let (Some(folder), Some(name)) = (from.parent(), from.file_name()) else { continue };
        let n = brought.iter().position(|b| b == folder).unwrap_or(brought.len());
        let rel = if n == 0 { "parts".to_string() } else { format!("parts-{n}") };
        if n == brought.len() {
            if folder.file_name().is_some_and(|f| f == "parts") {
                crate::packages::copy_tree_plain(folder, &dir.join(&rel), 0)?;
            } else {
                std::fs::create_dir(dir.join(&rel))?;
            }
            brought.push(folder.to_path_buf());
        }
        let to = dir.join(&rel).join(name);
        if !to.is_file() {
            std::fs::copy(&from, &to)?;
        }
        *v = Json::from(format!("{rel}/{}", name.to_string_lossy()));
    }
    Ok(())
}

/// (kind, id) of the folders under `packages/`
fn packages_in(dir: &Path) -> Vec<(String, String)> {
    let names = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    names(dir.join("packages")).into_iter().flat_map(|k| names(dir.join("packages").join(&k)).into_iter().map(move |id| (k.clone(), id))).collect()
}

/// Put the rice `id` into one archive that `rice install` takes: no links out of it, no hidden files. A rice with anything
/// wrong in it is not packed. `out`: the file, or a folder for it; the current folder without one.
pub fn pack(id: &str, out: Option<&Path>, reg: &Registry) -> Result<PathBuf> {
    let dir = rice::folders(&crate::packages::roots("rices"))
        .into_iter()
        .map(|(d, _)| d)
        .find(|d| d.file_name().is_some_and(|n| n == id))
        .with_context(|| say(tr_noop("there is no rice \"{id}\""), &[("id", &id)]))?;
    let said = crate::check::rice_said(&dir, reg);
    ensure!(said.is_empty(), "{id} has something wrong in it:\n{}", said.join("\n"));
    let name = format!("{id}.tar.gz");
    let out = match out {
        Some(p) if p.is_dir() => p.join(name),
        Some(p) => p.to_path_buf(),
        None => PathBuf::from(name),
    };
    ensure!(out.symlink_metadata().is_err(), "{} is there already", out.display());
    let tmp = crate::packages::secure_tmp()?;
    let made = (|| {
        let copy = tmp.join(id);
        crate::packages::copy_tree_plain(&dir, &copy, 0)?;
        strip_hidden(&copy)?;
        // the limits of installing
        crate::packages::sanitize(&copy, 0, &mut 0, &mut 0)?;
        let o = std::process::Command::new("bsdtar")
            // who packed it is nobody's business
            .args(["--uid", "0", "--gid", "0", "--uname", "", "--gname", "", "-a", "-cf"])
            .arg(std::path::absolute(&out)?)
            .arg("-C")
            .arg(&tmp)
            .arg(id)
            .output()
            .context("bsdtar not found")?;
        if !o.status.success() {
            bail!("bsdtar: {}", String::from_utf8_lossy(&o.stderr).trim());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    made.map(|_| out)
}
