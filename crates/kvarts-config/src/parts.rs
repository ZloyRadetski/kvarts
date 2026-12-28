//! Files a rice brings for single parts: pictures for their plates (`picture` of `style.toml`) and, with the user's
//! consent, QML that draws them (`code`). Both lie inside the rice folder. A picture is taken only if it is a plain
//! drawing: the elements of a list, nothing that runs, loads or grows without end.
use std::path::{Component, Path, PathBuf};

/// bytes of one picture
pub const MAX_BYTES: u64 = 64 * 1024;
/// width and height of a picture, in pixels
pub const MAX_SIDE: f64 = 512.0;
const MAX_VIEW_BOX: f64 = 4096.0;
const MAX_ELEMENTS: usize = 500;
const MAX_DEPTH: usize = 32;
const ELEMENTS: [&str; 16] = ["svg", "g", "defs", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "linearGradient", "radialGradient", "stop", "clipPath", "symbol", "use"];
const WORDS: [&str; 2] = ["title", "desc"];

/// `rel` as a path that stays in the folder: not absolute, no `..`, the extension `ext`, nothing a URL would read otherwise
pub fn relative(rel: &str, ext: &str) -> Result<(), String> {
    let p = Path::new(rel);
    if p.is_absolute() || !p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(format!("\"{rel}\" must be a path inside the rice, without \"..\""));
    }
    if rel.contains(['#', '?', '%', '\\']) || p.extension().is_none_or(|x| x != ext) {
        return Err(format!("\"{rel}\" must be the name of a .{ext} file, without # ? % \\"));
    }
    Ok(())
}

/// the file `rel` of the folder `dir`; no step of the way to it may be a link
pub fn inside(dir: &Path, rel: &str, ext: &str) -> Result<PathBuf, String> {
    relative(rel, ext)?;
    let mut at = dir.to_path_buf();
    for c in Path::new(rel).components() {
        at.push(c);
        if at.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{rel} is, or lies behind, a symbolic link"));
        }
    }
    if !at.is_file() {
        return Err(format!("there is no {rel}"));
    }
    Ok(at)
}

/// the text of a picture that passed [`svg`]
pub fn read_svg(file: &Path) -> Result<Svg, String> {
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(format!("is larger than {} KB", MAX_BYTES / 1024));
    }
    svg(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Svg {
    /// the `<svg>` element alone: what was around it (the declaration, comments) is dropped
    pub body: String,
    pub width: f64,
    pub height: f64,
}

fn length(v: Option<&str>) -> Option<f64> {
    let v = v?.trim();
    v.strip_suffix("px").unwrap_or(v).parse::<f64>().ok().filter(|n| (1.0..=MAX_SIDE).contains(n))
}

/// Is this a drawing and nothing more? The error names the line.
pub fn svg(text: &str) -> Result<Svg, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err(format!("is larger than {} KB", MAX_BYTES / 1024));
    }
    let doc = roxmltree::Document::parse(text).map_err(|e| match e {
        roxmltree::Error::DtdDetected => "a DOCTYPE and entities are not allowed".to_string(),
        e => e.to_string(),
    })?;
    let line = |at: usize| format!("line {}", doc.text_pos_at(at).row);
    if let Some(pi) = doc.descendants().find(|n| n.is_pi()) {
        return Err(format!("{}: processing instructions are not allowed", line(pi.range().start)));
    }
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err("the root element must be <svg>".into());
    }
    let (Some(width), Some(height)) = (length(root.attribute("width")), length(root.attribute("height"))) else {
        return Err(format!("{}: <svg> needs width and height in pixels, 1 to {MAX_SIDE}", line(root.range().start)));
    };
    if let Some(vb) = root.attribute("viewBox") {
        let n: Vec<f64> = vb.split([' ', ',']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
        if n.len() != 4 || n.iter().any(|v| v.abs() > MAX_VIEW_BOX) || n[2] <= 0.0 || n[3] <= 0.0 {
            return Err(format!("{}: viewBox must be four numbers up to {MAX_VIEW_BOX}", line(root.range().start)));
        }
    }
    let mut elements = 0;
    for e in root.descendants().filter(|n| n.is_element()) {
        let at = || line(e.range().start);
        let name = e.tag_name().name();
        elements += 1;
        if elements > MAX_ELEMENTS {
            return Err(format!("{}: more than {MAX_ELEMENTS} elements", at()));
        }
        if e.ancestors().count() > MAX_DEPTH {
            return Err(format!("{}: elements nested too deeply", at()));
        }
        let ours = e.tag_name().namespace().is_none_or(|n| n == "http://www.w3.org/2000/svg");
        if !ours || !(ELEMENTS.contains(&name) || WORDS.contains(&name)) || (name == "svg" && e != root) {
            return Err(format!("{}: <{name}> is not allowed", at()));
        }
        for a in e.attributes() {
            let (key, v) = (a.name(), a.value());
            if key.to_ascii_lowercase().starts_with("on") {
                return Err(format!("{}: the event attribute \"{key}\" is not allowed", at()));
            }
            if a.namespace() == Some("http://www.w3.org/XML/1998/namespace") && key != "space" {
                return Err(format!("{}: xml:{key} is not allowed", at()));
            }
            let local = v.starts_with('#');
            if key == "href" && !local {
                return Err(format!("{}: a link may only point into the picture (href=\"#id\")", at()));
            }
            let low = v.to_ascii_lowercase();
            let outside = low.split("url(").skip(1).any(|r| !r.trim_start_matches([' ', '\t', '\n', '"', '\'']).starts_with('#'));
            if outside || low.contains('@') || low.contains('\\') {
                return Err(format!("{}: {key}: only url(#id) is allowed, without @ and \\", at()));
            }
            for name in tokens(v) {
                if !["fill", "line", "text"].contains(&name) && !crate::theme::is_token(name) {
                    return Err(format!("{}: \"${name}\" is neither $fill, $line, $text nor a colour of the theme", at()));
                }
            }
        }
        // a `use` of something that has a `use` would double at every step
        if name == "use" {
            let to = e.attributes().find(|a| a.name() == "href").map(|a| &a.value()[1..]);
            let target = to.and_then(|id| root.descendants().find(|n| n.attribute("id") == Some(id)));
            if target.is_some_and(|t| t.descendants().any(|n| n.tag_name().name() == "use")) {
                return Err(format!("{}: <use> may not point at something that has a <use> in it", at()));
            }
        }
    }
    Ok(Svg { body: text[root.range()].to_string(), width, height })
}

/// the names written as `$name`
fn tokens(v: &str) -> impl Iterator<Item = &str> {
    v.split('$').skip(1).map(|r| &r[..r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(r.len())])
}

/// the picture with its colours put in: `currentColor` is `$fill`, and `colour` says what each `$name` is
pub fn recolour(body: &str, colour: &dyn Fn(&str) -> String) -> String {
    let body = body.replace("currentColor", "$fill");
    let mut parts = body.split('$');
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        let end = p.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(p.len());
        match &p[..end] {
            "" => out.push('$'),
            name => out += &colour(name),
        }
        out += &p[end..];
    }
    out
}

/// write a drawn picture into `dir` under a name made of what is in it
pub fn keep(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let file = dir.join(format!("{:016x}.svg", h.finish()));
    if !file.is_file() {
        std::fs::create_dir_all(dir)?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, &file)?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(inner: &str) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"32\" height=\"32px\">\n{inner}\n</svg>")
    }

    #[test]
    fn a_plain_drawing_is_taken_and_coloured() {
        let s = svg(&format!("<?xml version=\"1.0\"?>\n<!-- mine -->\n{}", doc("<defs><linearGradient id=\"g\"><stop offset=\"0\" stop-color=\"$red\"/></linearGradient><path id=\"p\" d=\"M0 0h9\"/></defs><rect width=\"32\" height=\"32\" fill=\"url(#g)\" style=\"stroke:$line\"/><use xlink:href=\"#p\" fill=\"currentColor\"/>"))).unwrap();
        assert!(s.body.starts_with("<svg") && s.body.ends_with("</svg>") && (s.width, s.height) == (32.0, 32.0));
        let out = recolour(&s.body, &|n| format!("[{n}]"));
        assert!(out.contains("stop-color=\"[red]\"") && out.contains("stroke:[line]") && out.contains("fill=\"[fill]\""), "{out}");
    }

    #[test]
    fn what_runs_loads_or_grows_is_refused_with_its_line() {
        for (inner, want) in [
            ("<script>x()</script>", "<script> is not allowed"),
            ("<rect onclick=\"x()\"/>", "event attribute"),
            ("<rect onLoad=\"x()\"/>", "event attribute"),
            ("<use href=\"file:///etc/passwd\"/>", "may only point into"),
            ("<use xlink:href=\"other.svg#a\"/>", "may only point into"),
            ("<foreignObject/>", "<foreignObject> is not allowed"),
            ("<image href=\"#a\"/>", "<image> is not allowed"),
            ("<style>@import 'x.css';</style>", "<style> is not allowed"),
            ("<a href=\"#a\"/>", "<a> is not allowed"),
            ("<svg/>", "<svg> is not allowed"),
            ("<rect fill=\"url(http://x/y)\"/>", "url(#id)"),
            ("<rect style=\"fill: URL( 'x.svg#a' )\"/>", "url(#id)"),
            ("<rect style=\"@import x\"/>", "url(#id)"),
            ("<rect style=\"fill:u\\72l(x)\"/>", "url(#id)"),
            ("<rect fill=\"&#117;rl(x)\"/>", "url(#id)"),
            ("<rect fill=\"$nothing\"/>", "colour of the theme"),
            ("<g id=\"a\"><use href=\"#b\"/></g><g id=\"b\"><use href=\"#a\"/></g>", "may not point at"),
            ("<?xml-stylesheet href=\"x\"?>", "processing"),
        ] {
            let why = svg(&doc(inner)).unwrap_err();
            assert!(why.contains(want) && why.contains("line 2"), "{inner}: {why}");
        }
        assert!(svg("<!DOCTYPE svg [<!ENTITY a \"b\">]><svg width=\"1\" height=\"1\">&a;</svg>").unwrap_err().contains("DOCTYPE"));
        assert!(svg("<svg width=\"9000\" height=\"1\"/>").is_err() && svg("<svg viewBox=\"0 0 9 9\"/>").is_err());
        assert!(svg("<svg width=\"1\" height=\"1\" viewBox=\"0 0 1e9 1\"/>").is_err());
        assert!(svg("<html/>").is_err() && svg("<svg width=\"1\" height=\"1\">").is_err());
        assert!(svg(&doc(&" ".repeat(MAX_BYTES as usize))).unwrap_err().contains("64 KB"));
        assert!(svg(&doc(&"<g/>".repeat(MAX_ELEMENTS))).unwrap_err().contains("elements"));
    }

    #[test]
    fn a_path_stays_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("kvarts-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rice/parts")).unwrap();
        std::fs::write(dir.join("rice/parts/a.svg"), "x").unwrap();
        std::fs::write(dir.join("secret.svg"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("secret.svg"), dir.join("rice/parts/link.svg")).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("rice/out")).unwrap();
        let rice = dir.join("rice");
        assert!(inside(&rice, "parts/a.svg", "svg").is_ok());
        for bad in ["../secret.svg", "parts/../../secret.svg", "/etc/a.svg", "parts/link.svg", "out/secret.svg", "parts/none.svg", "parts/a.svg#x", "parts/a.png", "parts"] {
            assert!(inside(&rice, bad, "svg").is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // KWin's pictures get a copy of a few controls only: one that leaves out what another of them is made of does not load
    #[test]
    fn the_kit_for_kwin_holds_what_its_controls_are_made_of() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("scripts/kvarts-kwin-kit")).unwrap();
        let taken: Vec<&str> = script.lines().find_map(|l| l.strip_prefix("controls=\"")).unwrap().trim_end_matches('"').split(' ').collect();
        let dir = root.join("shell/qml/Kvarts/Controls");
        let all: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.unwrap().file_name().to_str()?.strip_suffix(".qml").map(String::from)).collect();
        for name in &taken {
            let text = std::fs::read_to_string(dir.join(format!("{name}.qml"))).unwrap();
            for line in text.lines().map(|l| l.split("//").next().unwrap().trim_start()) {
                if let Some(used) = all.iter().find(|a| line.starts_with(&format!("{a} {{"))) {
                    assert!(taken.contains(&used.as_str()), "{name} is made of {used}, which scripts/kvarts-kwin-kit leaves out");
                }
            }
        }
    }
}
