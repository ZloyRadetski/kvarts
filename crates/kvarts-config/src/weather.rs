//! Weather packages (slot `weather`): what falls over the desktop and how a pile of it looks. Data only: the
//! `[weather]` table of the manifest and a few PNG pictures. The KWin effect `kwin/snow` draws it, inside KWin, so
//! nothing of a package is ever run there, and what reaches the effect was checked here (`packages/weather/README.md`).
use crate::manifest::Manifest;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

pub const MAX_FLAKES: usize = 16;
/// the largest side of a flake picture, px
pub const MAX_SIDE: u32 = 128;
const MAX_BYTES: u64 = 256 * 1024;

/// the `look` part of what the effect reads. In a package `flakes` are paths inside it, from `read` they are absolute
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// empty: the effect draws soft dots
    pub flakes: Vec<PathBuf>,
    /// smallest and largest flake, px
    pub size: [f64; 2],
    /// slowest and fastest fall, px per second
    pub fall: [f64; 2],
    pub sway: f64,
    pub weight: f64,
    pub stick: f64,
    pub slope: f64,
    pub top: String,
    pub bottom: String,
    pub edge: String,
    pub opacity: f64,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            flakes: vec![], size: [3.0, 9.0], fall: [30.0, 80.0], sway: 14.0, weight: 1.0, stick: 1.0, slope: 0.7,
            top: "#ffffff".into(), bottom: "#cfe0f2".into(), edge: "#8fa9c4".into(), opacity: 0.95,
        }
    }
}

/// The `[weather]` table of a manifest, checked without looking at the pictures. The error is for the package's author.
pub fn check(extra: &toml::Table) -> Result<Look, String> {
    let look: Look = match extra.get("weather") {
        Some(t) => t.clone().try_into().map_err(|e: toml::de::Error| format!("[weather]: {}", e.message()))?,
        None => return Err("no [weather] table".into()),
    };
    let within = |name: &str, v: f64, min: f64, max: f64| {
        if (min..=max).contains(&v) { Ok(()) } else { Err(format!("[weather] {name} = {v}: must be {min} to {max}")) }
    };
    for (name, [a, b], min, max) in [("size", look.size, 1.0, 64.0), ("fall", look.fall, 5.0, 600.0)] {
        within(name, a, min, max)?;
        within(name, b, min, max)?;
        if a > b { return Err(format!("[weather] {name}: the smaller number comes first")) }
    }
    within("sway", look.sway, 0.0, 80.0)?;
    within("weight", look.weight, 0.1, 10.0)?;
    within("stick", look.stick, 0.0, 3.0)?;
    within("slope", look.slope, 0.1, 3.0)?;
    within("opacity", look.opacity, 0.1, 1.0)?;
    for (name, c) in [("top", &look.top), ("bottom", &look.bottom), ("edge", &look.edge)] {
        // only #rrggbb: Qt reads eight digits with the alpha first
        if c.len() != 7 || !crate::theme::is_hex(c) { return Err(format!("[weather] {name} = \"{c}\": must be a colour like #cfe0f2")) }
    }
    if look.flakes.len() > MAX_FLAKES { return Err(format!("[weather] flakes: at most {MAX_FLAKES} pictures")) }
    for f in &look.flakes {
        if f.as_os_str().is_empty() || !f.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("[weather] flakes: \"{}\" is not inside the package", f.display()));
        }
        if f.extension().is_none_or(|e| e != "png") { return Err(format!("[weather] flakes: \"{}\" is not a .png", f.display())) }
    }
    Ok(look)
}

/// The look of the package in `dir`, with absolute paths of its pictures, and what was left out of it and why.
pub fn read(dir: &Path) -> Result<(Look, Vec<String>), String> {
    let m = Manifest::read(dir).ok_or("no kvarts.toml")?;
    if let Some(p) = m.problem("weather") { return Err(p.to_string()) }
    let mut look = check(&m.extra)?;
    let mut skipped = vec![];
    look.flakes = std::mem::take(&mut look.flakes).into_iter()
        .filter_map(|f| picture(dir, &f).map_err(|e| skipped.push(format!("{}: {e}", f.display()))).ok())
        .collect();
    Ok((look, skipped))
}

/// a picture that is safe to hand to KWin: really inside the package (links are followed), small, and it decodes
fn picture(dir: &Path, file: &Path) -> Result<PathBuf, String> {
    let root = dir.canonicalize().map_err(|e| e.to_string())?;
    let path = root.join(file).canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(&root) { return Err("leads out of the package".into()) }
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_BYTES { return Err(format!("not a file of at most {} KB", MAX_BYTES / 1024)) }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(MAX_SIDE), Some(MAX_SIDE));
    r.limits(limits);
    r.decode().map_err(|e| format!("not a PNG of at most {MAX_SIDE}x{MAX_SIDE}: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(body: &str) -> Result<Look, String> { check(&toml::from_str(&format!("[weather]\n{body}")).unwrap()) }

    fn package(name: &str, body: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-weather-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p")).unwrap();
        std::fs::write(d.join("p/kvarts.toml"), format!("id = \"p\"\napi = 1\nslot = \"weather\"\n[weather]\n{body}")).unwrap();
        d
    }

    fn png(path: &Path, side: u32) { image::RgbaImage::new(side, side).save(path).unwrap() }

    #[test]
    fn what_a_package_leaves_out_has_a_default() {
        assert_eq!(table("").unwrap(), Look::default());
        let l = table("size = [2, 4.5]\nweight = 2\ntop = \"#ABCDEF\"").unwrap();
        assert_eq!((l.size, l.weight, l.top.as_str(), l.sway), ([2.0, 4.5], 2.0, "#ABCDEF", 14.0));
    }

    #[test]
    fn bad_values_break_the_package() {
        for bad in [
            "size = 3", "size = [9, 3]", "size = [1, 2, 3]", "size = [0, 5]", "fall = [30, 1e9]", "sway = nan", "sway = \"much\"",
            "weight = 0", "stick = 4", "slope = inf", "opacity = -0.1", "top = \"white\"", "edge = \"#ffffffff\"", "bottom = \"#fff\"",
            "flakes = \"a.png\"", "flakes = [\"\"]", "flakes = [\"../a.png\"]", "flakes = [\"a/../../b.png\"]", "flakes = [\"/etc/a.png\"]", "flakes = [\"a.svg\"]",
        ] {
            assert!(table(bad).is_err(), "{bad}");
        }
        let many = vec!["\"a.png\""; MAX_FLAKES + 1].join(",");
        assert!(table(&format!("flakes = [{many}]")).is_err());
        assert!(check(&toml::Table::new()).is_err(), "a package without the table");
        let m = Manifest::parse("api = 1\nslot = \"weather\"\n[weather]\nstick = 7\n", false).unwrap();
        assert!(matches!(m.problem("weather"), Some(crate::manifest::Problem::Broken(_))), "so it is not installed and the default is used");
    }

    #[test]
    fn only_small_pictures_of_the_package_itself_are_handed_over() {
        let d = package("pictures", "flakes = [\"ok.png\", \"big.png\", \"text.png\", \"gone.png\", \"out.png\", \"dir/in.png\"]");
        let p = d.join("p");
        png(&p.join("ok.png"), 64);
        png(&p.join("big.png"), MAX_SIDE + 1);
        std::fs::write(p.join("text.png"), "not a picture").unwrap();
        png(&d.join("secret.png"), 8);
        std::os::unix::fs::symlink(d.join("secret.png"), p.join("out.png")).unwrap();
        std::fs::create_dir(p.join("dir")).unwrap();
        std::os::unix::fs::symlink(p.join("ok.png"), p.join("dir/in.png")).unwrap();
        let (look, skipped) = read(&p).unwrap();
        let ok = p.join("ok.png").canonicalize().unwrap();
        assert_eq!(look.flakes, [ok.clone(), ok]);
        assert_eq!(skipped.len(), 4, "{skipped:?}");
        assert!(skipped[3].contains("leads out"), "{skipped:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_shipped_packages_are_whole() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/weather");
        for d in std::fs::read_dir(root).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let (look, skipped) = read(&d).unwrap();
            assert!(!look.flakes.is_empty() && skipped.is_empty(), "{}: {skipped:?}", d.display());
        }
    }
}
