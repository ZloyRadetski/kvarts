//! `file://` addresses of local files.
use std::path::{Path, PathBuf};

/// Percent-encoded as the thumbnail specification wants it (GLib's set): the thumbnail cache is found by this text.
pub fn of(path: &Path) -> String {
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~!$&'()*+,;=:@".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn decode(s: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The local file an address (or an absolute path) names; None for anything else, another computer included.
pub fn local(s: &str) -> Option<PathBuf> {
    let s = s.trim();
    let path = match s.strip_prefix("file://") {
        Some(rest) => decode(rest.strip_prefix("localhost").unwrap_or(rest)),
        None => s.to_string(),
    };
    (path.starts_with('/') && !path.contains('\0')).then(|| path.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let p = Path::new("/a b/100%/ф#?.png");
        assert_eq!(of(p), "file:///a%20b/100%25/%D1%84%23%3F.png");
        assert_eq!(local(&of(p)).as_deref(), Some(p));
        assert_eq!(decode("a%20"), "a ");
        assert_eq!(decode("50%"), "50%");
    }

    #[test]
    fn only_files_of_this_computer() {
        assert_eq!(local("file://localhost/x"), Some("/x".into()));
        assert_eq!(local("/x"), Some("/x".into()));
        for no in ["file://nas/x", "https://a/b", "x", "", "file:///a%00b"] {
            assert_eq!(local(no), None, "{no}");
        }
    }
}
