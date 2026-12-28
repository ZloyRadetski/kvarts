//! One look for everything: a package or a module of the shell takes its plates from `Kvarts.Controls` and its colours
//! from `Theme` and `Style`, so that a rice changes them all. Whoever draws by hand says why, in a comment beside it:
//! `// data: …` when the colour or shape is content (a mark over a picture, a colour to choose), `// own: …` when it is
//! a drawing of that part alone. Free of that: round dots, the frames of other systems (`packages/decorations`), the
//! showcase, and `Theme.qml`, where the colours live.
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn qml(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            qml(&p, out);
        } else if p.extension().is_some_and(|e| e == "qml") {
            out.push(p);
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let root = root();
    let mut v = vec![];
    for d in ["packages", "shell", "rices"] {
        qml(&root.join(d), &mut v);
    }
    v.sort();
    v.into_iter()
        .map(|p| (p.strip_prefix(&root).unwrap().to_string_lossy().to_string(), std::fs::read_to_string(&p).unwrap()))
        .filter(|(n, _)| !n.contains("/decorations/") && !n.starts_with("shell/showcase/"))
        .collect()
}

fn explained(line: &str) -> bool {
    ["// data: ", "// own: "].iter().any(|m| line.split_once(m).is_some_and(|(_, why)| !why.trim().is_empty()))
}

/// the code of a line, without its comment (an address like `https://` is not one)
fn code(line: &str) -> &str {
    match line.find("//") {
        Some(i) if !line[..i].ends_with(':') => &line[..i],
        _ => line,
    }
}

fn by_hand(code: &str) -> bool {
    let quoted = code.split('"').skip(1).step_by(2);
    let named = |s: &str| ["white", "black", "red", "green", "blue", "gray", "grey", "yellow", "orange"].contains(&s);
    let hex = |s: &str| s.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
    quoted.into_iter().any(|s| hex(s) || named(s) && code.contains("olor"))
        || code.split("Qt.rgba(").skip(1).any(|a| {
            let mut n = a.split([',', ')']).take(3).map(|x| x.trim().parse::<f32>());
            n.all(|x| x.is_ok())
        })
}

#[test]
fn colours_come_from_the_theme() {
    let mut bad = vec![];
    for (name, text) in sources().iter().filter(|(n, _)| n != "shell/qml/Kvarts/Theme.qml") {
        for (i, l) in text.lines().enumerate() {
            if by_hand(code(l)) && !explained(l) {
                bad.push(format!("{name}:{}: {}", i + 1, l.trim()));
            }
        }
    }
    assert!(bad.is_empty(), "take the colour from Theme or Style, or say why not (`// data: …`):\n{}", bad.join("\n"));
}

/// the text of a `Rectangle` itself, without what is inside it
fn own_part(after: &str) -> String {
    let (mut depth, mut own) = (1, String::new());
    for line in after.split_inclusive('\n') {
        let c = code(line);
        for ch in c.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                own.push_str(&line[c.len()..]);
                return own;
            }
            // `border { … }` belongs to it
            if depth == 1 || ch == '{' {
                own.push(ch);
            }
        }
        if depth == 1 {
            own.push_str(&line[c.len()..]);
        }
        own.push('\n');
    }
    own
}

fn round(own: &str) -> bool {
    let value = |key: &str| {
        own.split([';', '\n', '{']).map(str::trim).find_map(|p| p.strip_prefix(key)?.trim_start().strip_prefix(':')).map(|v| v.trim().to_string())
    };
    let Some(r) = value("radius") else { return false };
    let half = |side: &str| r.starts_with(side) && r[side.len()..].trim_start().starts_with("/ 2");
    half("width") || half("height") || value("width").is_some_and(|w| w.parse::<f32>().ok().zip(r.parse::<f32>().ok()).is_some_and(|(w, r)| w == r * 2.0))
}

#[test]
fn plates_come_from_the_controls() {
    let mut bad = vec![];
    for (name, text) in sources().iter().filter(|(n, _)| !n.starts_with("shell/qml/Kvarts/Controls/")) {
        let mut at = 0;
        while let Some(i) = text[at..].find("Rectangle {") {
            let start = at + i;
            at = start + "Rectangle {".len();
            let line = text[..start].rfind('\n').map_or(0, |n| n + 1);
            if text[line..start].contains("//") || text[..start].ends_with(|c: char| c.is_alphanumeric()) {
                continue;
            }
            let own = own_part(&text[at..]);
            let shaped = own.split([';', '\n', '{']).map(str::trim).any(|p| p.starts_with("radius:") || p.starts_with("border"));
            if shaped && !round(&own) && !own.lines().any(explained) {
                bad.push(format!("{name}:{}", text[..start].matches('\n').count() + 1));
            }
        }
    }
    assert!(bad.is_empty(), "a plate with corners or a border is a `Surface`, a `Panel` or another part of Kvarts.Controls; \
                             if this one is a drawing of its own, say so beside it (`// own: …`):\n{}", bad.join("\n"));
}

/// KDE's icon library crashes when one thread looks a name up while another draws an icon (`Icons.apart`)
#[test]
fn icons_of_the_theme_stay_on_one_thread() {
    let mut bad = vec![];
    for (name, text) in sources() {
        let lines: Vec<&str> = text.lines().collect();
        for (i, _) in lines.iter().enumerate().filter(|(_, l)| code(l).contains("asynchronous: true")) {
            let near = &lines[i.saturating_sub(4)..(i + 5).min(lines.len())];
            if near.iter().any(|l| code(l).contains("iconPath(")) {
                bad.push(format!("{name}:{}", i + 1));
            }
        }
    }
    assert!(bad.is_empty(), "write `asynchronous: Icons.apart(source)`:\n{}", bad.join("\n"));
}

/// the lock screen cannot reach `Kvarts.Controls`, so it has a copy of the shader of glass
#[test]
fn the_glass_of_the_lock_screen_is_the_one_of_the_widgets() {
    for f in ["glass.frag", "glass.frag.qsb"] {
        let [a, b] = ["shell/qml/Kvarts/Controls", "packages/greeter/kvarts"].map(|d| std::fs::read(root().join(d).join(f)).unwrap());
        assert!(a == b, "copy {f} from shell/qml/Kvarts/Controls to packages/greeter/kvarts");
    }
}

/// KWin draws glass behind windows and `glass.frag` inside them: one plate must not look like two kinds of glass
#[test]
fn both_glasses_bend_and_shine_alike() {
    let part = |f: &str| {
        let text = std::fs::read_to_string(root().join(f)).unwrap();
        let from = text.find("// ---- liquid glass").unwrap_or_else(|| panic!("{f}: the shared part is gone"));
        let to = text.find("// ---- end of liquid glass").unwrap();
        text[from..to].to_string()
    };
    assert!(part("kwin/glass/liquid.h") == part("shell/qml/Kvarts/Controls/glass.frag"),
            "the part between the marks is the same text in both files");
}

/// GLSL 1.20 and ES 1.00 have no `%`: with one, a shader of the shell is compiled by nothing on OpenGL and draws nothing
#[test]
fn shaders_of_the_shell_keep_to_old_glsl() {
    let dir = root().join("shell/qml/Kvarts/Controls");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "frag") {
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(!text.lines().any(|l| l.split("//").next().unwrap().contains('%')), "{}: `%` is not in GLSL 1.20", path.display());
        }
    }
}

/// The glass under a plate is chosen by the name of its layer (`glass_json` in kvarts-configd): a window of a layer that
/// names none gets no glass, only the thin paint that was meant to lie on it.
#[test]
fn layers_of_the_shell_have_names() {
    // (not shell/greeter: the login screen is a program of its own and draws its glass itself)
    let mut todo: Vec<_> = ["shell/kvarts", "shell/qml", "packages"].iter().map(|d| root().join(d)).collect();
    while let Some(dir) = todo.pop() {
        for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_some_and(|x| x == "qml") {
                let text = std::fs::read_to_string(&p).unwrap();
                let layers = text.lines().any(|l| l.trim_start().starts_with("PanelWindow {"));
                assert!(!layers || text.contains("WlrLayershell.namespace"), "{}: a PanelWindow without WlrLayershell.namespace", p.display());
            }
        }
    }
}

/// the glass, its lens, the fill and hairline of a plate and the light of a press have one shape of corners
#[test]
fn corners_have_one_shape() {
    let part = |f: &str| {
        let text = std::fs::read_to_string(root().join(f)).unwrap();
        let from = text.find("// ---- corner shape").unwrap_or_else(|| panic!("{f}: the shared corner is gone"));
        let to = text.find("// ---- end of corner shape").unwrap();
        text[from..to].to_string()
    };
    let glass = part("kwin/glass/liquid.h");
    for f in ["glass", "lens", "cut", "glow"] {
        assert!(part(&format!("shell/qml/Kvarts/Controls/{f}.frag")) == glass, "{f}.frag: the corner is not that of kwin/glass/liquid.h");
    }
}
