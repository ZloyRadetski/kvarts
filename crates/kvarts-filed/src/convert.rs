//! "Convert to" of the file manager: a table of programs (`converters.toml`), which anyone can add to.
use crate::archive::{self, Fail, Tick};
use kvarts_config::i18n::tr;
use kvarts_proto::Conversion;
use serde::Deserialize;
use std::path::{Path, PathBuf};

const BUILT_IN: &str = include_str!("../../../converters.toml");
const PDF: &str = "kvarts:pdf";

#[derive(Debug, Clone, Deserialize)]
pub struct Converter {
    from: Vec<String>,
    to: String,
    run: Vec<String>,
    #[serde(default)]
    pub join: bool,
}

#[derive(Default, Deserialize)]
struct Table {
    #[serde(default)]
    converter: Vec<Converter>,
}

/// What can be done here: the user's own entries first, then the usual ones
pub fn table() -> Vec<Converter> {
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map_or_else(|| crate::fs::home_dir().join(".config"), PathBuf::from);
    let own = std::fs::read_to_string(config.join("kvarts/converters.toml")).ok();
    let own = own.and_then(|t| toml::from_str::<Table>(&t).map_err(|e| eprintln!("kvarts-filed: converters.toml: {e}")).ok()).unwrap_or_default();
    let built_in: Table = toml::from_str(BUILT_IN).expect("converters.toml");
    let usable = |c: &Converter| {
        let plain = !c.to.is_empty() && c.to.chars().all(|x| x.is_ascii_alphanumeric());
        plain && c.run.first().is_some_and(|p| p == PDF || archive::has(p))
    };
    own.converter.into_iter().chain(built_in.converter).filter(usable).collect()
}

pub fn offers(table: &[Converter]) -> Vec<Conversion> {
    table.iter().map(|c| Conversion { from: c.from.clone(), to: c.to.clone(), join: c.join }).collect()
}

pub fn way<'a>(table: &'a [Converter], file: &Path, to: &str) -> Option<&'a Converter> {
    let ext = file.extension()?.to_str()?.to_ascii_lowercase();
    table.iter().find(|c| c.to == to && c.from.contains(&ext))
}

/// Make the new file (or files) in the empty folder `dir`
pub fn run(way: &Converter, from: &[PathBuf], dir: &Path, stem: &str, tick: &mut Tick) -> Result<(), Fail> {
    let out = dir.join(format!("{stem}.{}", way.to));
    if way.run[0] == PDF {
        return pdf(from, &out, tick);
    }
    let mut cmd = archive::quiet(&way.run[0]);
    for arg in &way.run[1..] {
        if arg == "{in}" {
            cmd.args(from);
            continue;
        }
        let first = &from[0];
        // paths as they are, also when they are not valid text
        let mut made = std::ffi::OsString::new();
        let mut rest = arg.as_str();
        while let Some(i) = rest.find('{') {
            made.push(&rest[..i]);
            rest = &rest[i..];
            let known = [("{in}", first.clone()), ("{out}", out.clone()), ("{base}", dir.join(stem)), ("{dir}", dir.into())];
            match known.iter().find(|(k, _)| rest.starts_with(k)) {
                Some((k, v)) => {
                    made.push(v);
                    rest = &rest[k.len()..];
                }
                None => {
                    made.push("{");
                    rest = &rest[1..];
                }
            }
        }
        made.push(rest);
        cmd.arg(made);
    }
    let done = archive::run(&mut cmd, None, tick)?;
    if done.ok {
        return Ok(());
    }
    let name = first_name(from);
    let why = done.err.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(160).collect::<String>();
    Err(Fail::Other(tr("{name} was not converted: {why}").replace("{name}", &name).replace("{why}", &why)))
}

fn first_name(from: &[PathBuf]) -> String {
    from.first().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned()
}

/// Each picture is a page of its own proportions, as large as fits A4
fn pdf(from: &[PathBuf], to: &Path, tick: &mut Tick) -> Result<(), Fail> {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
    let mut at = 0u64;
    let mut places = vec![];
    let mut put = |out: &mut std::io::BufWriter<std::fs::File>, parts: &[&[u8]], object: bool| -> std::io::Result<()> {
        if object {
            places.push(at);
        }
        for p in parts {
            out.write_all(p)?;
            at += p.len() as u64;
        }
        Ok(())
    };
    put(&mut out, &[b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"], false)?;
    let kids: String = (0..from.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    put(&mut out, &[b"1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n"], true)?;
    put(&mut out, &[format!("2 0 obj\n<</Type/Pages/Kids[{kids}]/Count {}>>\nendobj\n", from.len()).as_bytes()], true)?;
    for (i, file) in from.iter().enumerate() {
        // the group is only for stopping a program: there is none here
        if tick(0, 0) {
            return Err(Fail::Stopped);
        }
        let (jpeg, w, h, grey) = page(file).map_err(|e| {
            let name = first_name(std::slice::from_ref(file));
            Fail::Other(tr("{name} was not converted: {why}").replace("{name}", &name).replace("{why}", &e.to_string()))
        })?;
        let k = 842.0 / w.max(h) as f64;
        let (pw, ph) = (w as f64 * k, h as f64 * k);
        let n = 3 + i * 3;
        let draw = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /I Do Q");
        let head = format!(
            "{n} 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Resources<</XObject<</I {} 0 R>>>>/Contents {} 0 R>>\nendobj\n",
            n + 2,
            n + 1
        );
        put(&mut out, &[head.as_bytes()], true)?;
        put(&mut out, &[format!("{} 0 obj\n<</Length {}>>\nstream\n{draw}\nendstream\nendobj\n", n + 1, draw.len()).as_bytes()], true)?;
        let color = if grey { "DeviceGray" } else { "DeviceRGB" };
        let head = format!(
            "{} 0 obj\n<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/{color}/BitsPerComponent 8/Filter/DCTDecode/Length {}>>\nstream\n",
            n + 2,
            jpeg.len()
        );
        put(&mut out, &[head.as_bytes(), &jpeg, b"\nendstream\nendobj\n"], true)?;
    }
    let start = at;
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1);
    for p in &places {
        tail.push_str(&format!("{p:010} 00000 n \n"));
    }
    tail.push_str(&format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n", places.len() + 1));
    out.write_all(tail.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// The picture as a JPEG: a photo goes in untouched, anything else is put on white
fn page(file: &Path) -> Result<(Vec<u8>, u32, u32, bool), Box<dyn std::error::Error>> {
    use image::{ColorType, DynamicImage, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
    let reader = ImageReader::open(file)?.with_guessed_format()?;
    let jpeg = reader.format() == Some(ImageFormat::Jpeg);
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let color = decoder.original_color_type();
    if jpeg && turn == Orientation::NoTransforms && matches!(color, image::ExtendedColorType::Rgb8 | image::ExtendedColorType::L8) {
        return Ok((std::fs::read(file)?, w, h, color == image::ExtendedColorType::L8));
    }
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(turn);
    let mut rgba = img.to_rgba8();
    for p in rgba.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    let rgb = DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode(&rgb, rgb.width(), rgb.height(), ColorType::Rgb8.into())?;
    Ok((out, rgb.width(), rgb.height(), false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole_and_pictures_become_one_document() {
        let t: Table = toml::from_str(BUILT_IN).unwrap();
        assert!(t.converter.iter().all(|c| !c.from.is_empty() && !c.from.contains(&c.to) && !c.run.is_empty()));

        let dir = std::env::temp_dir().join(format!("kvarts-convert-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("out")).unwrap();
        let (a, b) = (dir.join("a.png"), dir.join("b.JPG"));
        image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 128])).save(&a).unwrap();
        image::RgbImage::from_pixel(20, 40, image::Rgb([0, 0, 255])).save(&b).unwrap();
        let table = table();
        let way = way(&table, &b, "pdf").unwrap();
        run(way, &[a, b.clone()], &dir.join("out"), "a", &mut |_, _| false).unwrap();
        let made = std::fs::read(dir.join("out/a.pdf")).unwrap();
        let text = String::from_utf8_lossy(&made);
        assert!(text.contains("/Count 2") && text.contains("startxref"));
        let photo = std::fs::read(&b).unwrap();
        assert!(made.windows(photo.len()).any(|w| w == photo), "a photo goes in untouched");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
