//! What a view needs to draw the files of a folder the way they are: proportions of pictures, what lies in the
//! folders, how texts begin. Asked for a whole folder at once, so the page is laid out once.

use kvarts_proto::{FileMeta, FilePeek};
use std::path::Path;
use std::time::{Duration, Instant};

/// Of one kind, in one request: a folder with more is still shown, only plainer
const MAX_IMAGES: usize = 5000;
const MAX_DIRS: usize = 600;
const MAX_TEXTS: usize = 400;
const MAX_VIDEOS: usize = 60;
/// Things looked through in one folder
const MAX_ENTRIES: usize = 10_000;
const PICS: usize = 2;
const LINES: usize = 9;
/// On a slow disk the answer comes in parts
const PART_EVERY: Duration = Duration::from_millis(200);

/// `send` gets the next part (maybe empty) and says whether anyone still waits for the rest
pub fn all(paths: Vec<String>, video: bool, mut send: impl FnMut(Vec<FilePeek>) -> bool) {
    let (mut images, mut dirs, mut texts, mut videos) = (vec![], vec![], vec![], vec![]);
    for path in paths {
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        let ext = Path::new(&path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let (list, max) = match crate::fs::classify(&ext, meta.is_dir()).0 {
            "dir" => (&mut dirs, MAX_DIRS),
            // a pipe with a name of a text would keep the reader waiting forever
            _ if !meta.is_file() => continue,
            "image" => (&mut images, MAX_IMAGES),
            "text" => (&mut texts, MAX_TEXTS),
            "video" if video => (&mut videos, MAX_VIDEOS),
            _ => continue,
        };
        if list.len() < max {
            list.push(path);
        }
    }
    type Look = fn(&Path, &mut FilePeek);
    let rounds: [(Vec<String>, Look); 4] = [(images, image), (dirs, dir), (texts, text), (videos, film)];
    for (list, look) in rounds {
        let (mut part, mut since) = (vec![], Instant::now());
        for path in list {
            let mut p = FilePeek::default();
            look(Path::new(&path), &mut p);
            p.path = path;
            part.push(p);
            if since.elapsed() >= PART_EVERY {
                if !send(std::mem::take(&mut part)) {
                    return;
                }
                since = Instant::now();
            }
        }
        if !send(part) {
            return;
        }
    }
}

fn image(path: &Path, out: &mut FilePeek) {
    (out.width, out.height) = crate::thumbs::upright_size(path).unwrap_or_default();
}

fn dir(path: &Path, out: &mut FilePeek) {
    let Ok(rd) = std::fs::read_dir(path) else { return };
    // Keep only the PICS lexicographically smallest image names without allocating all 10k paths.
    let mut best: Vec<String> = Vec::with_capacity(PICS + 1);
    for e in rd.take(MAX_ENTRIES).flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        out.count += 1;
        let ext = Path::new(name.as_ref()).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if crate::fs::classify(&ext, false).0 == "image"
            && (best.len() < PICS || name.as_ref() < best[PICS - 1].as_str())
            && e.file_type().is_ok_and(|t| t.is_file())
        {
            best.push(name.into_owned());
            best.sort();
            best.truncate(PICS);
        }
    }
    out.pics = best.into_iter().map(|n| path.join(n).to_string_lossy().into_owned()).collect();
}

fn text(path: &Path, out: &mut FilePeek) {
    out.lines = crate::meta::peek_text_lines(path);
    out.lines.truncate(LINES);
}

fn film(path: &Path, out: &mut FilePeek) {
    let mut m = FileMeta::default();
    crate::meta::probe_media(path, &mut m);
    (out.width, out.height, out.duration_ms) = (m.width, m.height, m.duration_ms.min(u32::MAX as u64) as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_proportions_contents_and_beginnings() {
        let d = std::env::temp_dir().join(format!("kvarts-peek-{}", std::process::id()));
        std::fs::create_dir_all(d.join("trip")).unwrap();
        let at = |n: &str| d.join(n).to_string_lossy().into_owned();
        image::RgbImage::new(30, 20).save(d.join("trip/b.png")).unwrap();
        for n in ["trip/a.png", "trip/c.png"] {
            std::fs::copy(d.join("trip/b.png"), d.join(n)).unwrap();
        }
        std::fs::write(d.join("trip/.hidden"), "x").unwrap();
        std::fs::write(d.join("n.txt"), "one\ntwo\n").unwrap();

        let mut got = vec![];
        all(vec![at("n.txt"), at("trip"), at("trip/b.png"), at("gone.png")], false, |p| {
            got.extend(p);
            true
        });
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(got.len(), 3, "a missing file is left out");
        assert_eq!((got[0].width, got[0].height), (30, 20), "pictures come first");
        assert_eq!((got[1].count, got[1].pics.clone()), (3, vec![at("trip/a.png"), at("trip/b.png")]));
        assert_eq!(got[2].lines, ["one", "two"]);
    }

    #[test]
    fn stops_when_nobody_waits() {
        let mut parts = 0;
        all(vec!["/".into()], false, |_| {
            parts += 1;
            false
        });
        assert_eq!(parts, 1);
    }
}
