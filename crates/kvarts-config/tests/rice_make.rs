//! `rice new`, `save` and `pack` on a data folder of their own. One test: the folders are named by the environment.

use kvarts_config::{check, packages, rice_make, Registry, Store, Themes};
use serde_json::json;
use std::path::Path;

fn files(dir: &Path, at: &str, out: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let name = format!("{at}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            files(&e.path(), &format!("{name}/"), out);
        } else {
            out.push((name, std::fs::read(e.path()).unwrap()));
        }
    }
    out.sort();
}

#[test]
fn a_rice_of_ones_own_is_made_kept_and_packed() {
    let tree = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let base = std::env::temp_dir().join(format!("kvarts-make-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("data");
    std::fs::create_dir_all(data.join("kvarts/builtin")).unwrap();
    std::fs::create_dir_all(base.join("config")).unwrap();
    for e in std::fs::read_dir(tree.join("packages")).unwrap().flatten() {
        std::os::unix::fs::symlink(e.path(), data.join("kvarts/builtin").join(e.file_name())).unwrap();
    }
    std::os::unix::fs::symlink(tree.join("rices"), data.join("kvarts/builtin/rices")).unwrap();
    for (k, v) in [("HOME", base.clone()), ("XDG_DATA_HOME", data.clone()), ("XDG_DATA_DIRS", base.join("none")), ("XDG_RUNTIME_DIR", base.clone()), ("KVARTS_CONFIG_DIR", base.join("config")), ("KVARTS_SETTINGS_PATH", tree.join("settings")), ("KVARTS_THEMES_PATH", tree.join("themes")), ("KVARTS_SLOTS", tree.join("slots.toml"))] {
        // the only test of this file: nothing else reads the environment meanwhile
        unsafe { std::env::set_var(k, v) };
    }
    unsafe { std::env::remove_var("KVARTS_RICES_PATH") };
    let own = data.join("kvarts/rices");
    let clean = |dir: &Path| assert_eq!(check::rice_said(dir, &Registry::load()), Vec::<String>::new(), "{}", dir.display());

    // new: valid at once, with the examples in it too
    let dir = rice_make::new("mine", None).unwrap();
    assert_eq!(dir, own.join("mine"));
    clean(&dir);
    for f in ["kvarts.toml", "theme.toml", "settings.toml", "style.toml"] {
        let text = std::fs::read_to_string(dir.join(f)).unwrap();
        let used: String = text.lines().map(|l| l.strip_prefix('#').filter(|r| !r.starts_with(' ')).unwrap_or(l).to_string() + "\n").collect();
        std::fs::write(dir.join(f), used).unwrap();
    }
    clean(&dir);
    clean(&rice_make::new("over", Some("mine")).unwrap());
    for bad in ["mine", "kvarts", "liquid-glass", "", "../x", "a b", "x.old", "Big", "-x"] {
        assert!(rice_make::new(bad, None).is_err(), "{bad}");
    }
    assert!(rice_make::new("third", Some("nothing")).is_err());
    assert!(!own.join("third").exists());

    // save: the look goes along, what is the owner's own does not
    let launcher = data.join("kvarts/launchers/fancy");
    std::fs::create_dir_all(&launcher).unwrap();
    std::fs::write(launcher.join("kvarts.toml"), "id = \"fancy\"\nslot = \"launcher\"\napi = 1\n").unwrap();
    std::fs::write(launcher.join("Main.qml"), "Item { property int w: Config.launchers.fancy.width }\n").unwrap();
    std::fs::write(launcher.join("settings.toml"), "extends = \"launcher\"\n[[section]]\nid = \"fancy\"\n[[section.field]]\nkey = \"launchers.fancy.width\"\nkind = \"slider\"\ndefault = 800\nmin = 1\nmax = 2000\ntitle = \"Width\"\n").unwrap();
    std::fs::write(launcher.join(".secret"), "x").unwrap();
    let picture = base.join("Secret holiday.png");
    std::fs::write(&picture, "png").unwrap();
    let mut store = Store::load();
    let private = [
        ("wallpaper.path", json!(picture.to_str().unwrap())),
        ("wallpaper.folder", json!("/home/somebody/Pictures")),
        ("panel-parts.note.text", json!("call the bank")),
        ("panel-parts.tray.hidden", json!(["secretapp"])),
        ("launchers.kvarts.picture", json!("/home/somebody/face.png")),
        ("lockscreen.kvarts.picture", json!("/home/somebody/door.png")),
        ("taskbar.pinned", json!(["secretapp"])),
        ("proxy.http.host", json!("secret.lan")),
        ("desktop.widgets", json!([{"kind": "note", "text": "secret"}])),
    ];
    let look = [("anim.scale", json!(1.5)), ("theme.colors.accent", json!("#123456")), ("style.size.row", json!(50)), ("slot.launcher", json!("fancy")), ("launchers.fancy.width", json!(900))];
    for (k, v) in private.iter().chain(&look) {
        store.set(k, v);
    }
    let saved = rice_make::save("kept", "My \"look\"", false, &Registry::load(), &Themes::load(), &store).unwrap();
    assert_eq!(saved.left, Vec::<String>::new());
    clean(&saved.dir);
    let mut kept = vec![];
    files(&saved.dir, "", &mut kept);
    let all: String = kept.iter().map(|(n, c)| format!("{n}\n{}\n", String::from_utf8_lossy(c))).collect();
    for secret in ["somebody", "Secret", "secret", "bank", "wallpaper"] {
        assert!(!all.replace("#", "").contains(secret), "{secret}: {all}");
    }
    for part in ["anim.scale = 1.5", "accent = \"#123456\"", "size.row = 50", "launcher = \"kept-fancy\"", "launchers.kept-fancy.width = 900", "packages/launchers/kept-fancy/Main.qml", "Config.launchers.kept-fancy"] {
        assert!(all.contains(part), "{part}: {all}");
    }
    // the picture only when asked for, and not under its name
    let with = rice_make::save("kept-2", "Two", true, &Registry::load(), &Themes::load(), &store).unwrap();
    clean(&with.dir);
    assert!(with.dir.join("wallpapers/wallpaper.png").is_file());

    // pack, install elsewhere: the same files, without the hidden ones and links
    std::fs::write(saved.dir.join(".git-token"), "x").unwrap();
    std::os::unix::fs::symlink(&picture, saved.dir.join("link.png")).unwrap();
    let archive = rice_make::pack("kept", Some(&base), &Registry::load()).unwrap();
    assert!(rice_make::pack("kept", Some(&base), &Registry::load()).is_err(), "not over an archive that is there");
    unsafe { std::env::set_var("XDG_DATA_HOME", base.join("other")) };
    assert_eq!(packages::install("rices", &archive, true).unwrap(), ["kept"]);
    let mut there = vec![];
    files(&base.join("other/kvarts/rices/kept"), "", &mut there);
    assert_eq!(there, kept);
    unsafe { std::env::set_var("XDG_DATA_HOME", &data) };
    std::fs::write(saved.dir.join("style.toml"), "[size]\nrwo = 1\n").unwrap();
    let refused = rice_make::pack("kept", Some(&base.join("again.tar.gz")), &Registry::load()).unwrap_err().to_string();
    assert!(refused.contains("style.toml:2: "), "{refused}");
    std::fs::remove_dir_all(&base).unwrap();
}
