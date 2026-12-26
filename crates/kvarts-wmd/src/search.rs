//! Search by picture. The browser itself sends the picture: a small local page holds it and submits it as a form,
//! so the search runs in the user's own session and through the browser's proxy. Sent by a program of ours, the
//! results stayed empty in the browser (Google ties them to whoever uploaded the picture, or takes it for a robot).
use crate::thumbs;
use anyhow::Result;
use std::{
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Where the picture goes and the form field it goes in. Google Lens has no official address for this.
const ENGINE: (&str, &str) = ("https://lens.google.com/v3/upload?ep=ccm", "encoded_image");
/// more does not find more, it only takes longer to send
const MAX: (u32, u32) = (1600, 1600);
/// a browser that has to start first needs a while to read the page
pub const PAGE_LIFE: Duration = Duration::from_secs(120);

fn page(png: &[u8]) -> String {
    let (url, field) = ENGINE;
    let data = kvarts_proto::base64::encode(png);
    format!(
        r#"<!doctype html><meta charset="utf-8"><meta name="referrer" content="no-referrer"><meta name="color-scheme" content="light dark"><title>Google Lens</title>
<form id="f" method="post" enctype="multipart/form-data" action="{url}"><input id="i" type="file" name="{field}" hidden></form>
<script>
const bytes = Uint8Array.from(atob("{data}"), c => c.charCodeAt(0)), files = new DataTransfer()
files.items.add(new File([bytes], "image.png", {{ type: "image/png" }}))
document.getElementById("i").files = files.files
document.getElementById("f").submit()
</script>
"#
    )
}

/// The picture is written anew: smaller, and with nothing in it but the pixels.
pub fn write_page(dir: &Path, img: &thumbs::Image) -> Result<PathBuf> {
    let name = format!("search-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
    let png = dir.join(format!("{name}.png"));
    let saved = thumbs::save_full(dir, &png, &thumbs::shrink_to(img, MAX));
    let bytes = saved.and_then(|_| Ok(std::fs::read(&png)?));
    let _ = std::fs::remove_file(&png);
    let bytes = bytes?;
    let html = dir.join(format!("{name}.html"));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&html)?;
    f.write_all(page(&bytes).as_bytes())?;
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn page_holds_a_smaller_picture_and_only_the_owner_reads_it() {
        let dir = std::env::temp_dir().join(format!("kvarts-search-{}", std::process::id()));
        let img = thumbs::Image { w: 3200, h: 100, px: vec![255; 3200 * 100 * 4] };
        let html = write_page(&dir, &img).unwrap();
        assert_eq!(std::fs::metadata(&html).unwrap().permissions().mode() & 0o777, 0o600);
        let text = std::fs::read_to_string(&html).unwrap();
        assert!(text.contains(r#"action="https://lens.google.com/"#) && text.contains(r#"name="encoded_image""#));
        // the PNG header: signature, IHDR, then 1600 x 50
        let head = kvarts_proto::base64::encode(&[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 6, 64, 0, 0, 0, 50]);
        assert!(text.contains(&format!("atob(\"{head}")));
        // the picture itself is not left behind
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
