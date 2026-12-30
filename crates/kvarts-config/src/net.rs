//! Fetching over https, for every part of Kvarts: `curl` does the transfer, through the session's proxy.
//! Only https is spoken, also after a redirect, and the user's ~/.curlrc is not read.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::Duration;

/// Why there is no file.
#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// no connection, or the server said no; curl's own words
    Network(String),
    /// it arrived, and is not the file that was asked for
    Checksum,
    Disk(String),
    Canceled,
}

impl Fail {
    /// the short name that the user interface translates
    pub fn code(&self) -> &'static str {
        match self {
            Fail::Network(_) => "network",
            Fail::Checksum => "checksum",
            Fail::Disk(_) => "disk",
            Fail::Canceled => "canceled",
        }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fail::Network(why) | Fail::Disk(why) => write!(f, "{}: {why}", self.code()),
            _ => f.write_str(self.code()),
        }
    }
}

impl std::error::Error for Fail {}

/// The session's proxy as kvarts-netd wrote it (this program may be older than the setting).
fn proxy_env() -> Vec<(String, String)> {
    let dir = std::env::var_os("KVARTS_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("kvarts")));
    parse_env(&dir.and_then(|d| std::fs::read_to_string(d.join("proxy.env")).ok()).unwrap_or_default())
}

fn parse_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.strip_prefix("export ")?.split_once('='))
        .map(|(k, v)| (k.to_string(), v.trim_matches('\'').replace("'\\''", "'")))
        .collect()
}

fn curl(max_bytes: u64) -> Command {
    let mut c = Command::new("curl");
    // -q has to come first: it is about the file with the user's own options
    c.args(["-q", "--fail", "--location", "--silent", "--show-error", "--proto", "=https", "--proto-redir", "=https"])
        .args(["--connect-timeout", "20", "--max-filesize", &max_bytes.to_string()])
        .envs(proxy_env());
    c
}

/// A small answer, held in memory.
pub fn get(url: &str, max_bytes: u64, within: Duration) -> Result<Vec<u8>, Fail> {
    let out = curl(max_bytes)
        .args(["--max-time", &within.as_secs().to_string(), "--", url])
        .output()
        .map_err(|e| Fail::Network(format!("curl: {e}")))?;
    if !out.status.success() {
        return Err(Fail::Network(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(out.stdout)
}

/// Waits for `child`, calling `tick` meanwhile; `None` when `stop` said so.
fn wait(child: &mut Child, stop: impl Fn() -> bool, mut tick: impl FnMut()) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if stop() {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        tick();
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// A file of at most `max_bytes`, which takes its name `to` only after its checksum matched. `tick` hears how many
/// bytes have arrived.
pub fn download(url: &str, sha256: &str, max_bytes: u64, to: &Path, stop: impl Fn() -> bool, mut tick: impl FnMut(u64)) -> Result<(), Fail> {
    if sha256.len() != 64 {
        return Err(Fail::Checksum);
    }
    let disk = |e: std::io::Error| Fail::Disk(e.to_string());
    let part = to.with_extension("part");
    let fetched = (|| {
        let mut child = curl(max_bytes)
            // a transfer that stalls is given up on, however long the whole may take
            .args(["--speed-limit", "1000", "--speed-time", "60", "--output"])
            .arg(&part)
            .args(["--", url])
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| Fail::Network(format!("curl: {e}")))?;
        let status = wait(&mut child, stop, || tick(std::fs::metadata(&part).map_or(0, |m| m.len()))).map_err(disk)?;
        if !status.ok_or(Fail::Canceled)?.success() {
            let why = child.stderr.take().and_then(|e| std::io::read_to_string(e).ok()).unwrap_or_default();
            return Err(Fail::Network(why.trim().to_string()));
        }
        if self::sha256(&part).map_err(disk)? != sha256 {
            return Err(Fail::Checksum);
        }
        std::fs::rename(&part, to).map_err(disk)
    })();
    if fetched.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    fetched
}

/// The SHA-256 of a file, in hex.
pub fn sha256(file: &Path) -> std::io::Result<String> {
    // from the input: the name of a file could change how sha256sum writes its line
    let out = Command::new("sha256sum").stdin(std::fs::File::open(file)?).output()?;
    if !out.status.success() {
        return Err(std::io::Error::other("sha256sum failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).chars().take(64).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_download_ends_its_curl() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let stop = std::cell::Cell::new(false);
        assert!(wait(&mut child, || stop.get(), || stop.set(true)).unwrap().is_none());
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn only_https_is_fetched() {
        let f = std::env::temp_dir().join(format!("kvarts-net-{}", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        let sum = sha256(&f).unwrap();
        assert_eq!(sum, "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881");
        let url = format!("file://{}", f.display());
        assert_eq!(get(&url, 100, Duration::from_secs(5)).unwrap_err().code(), "network");
        let to = f.with_extension("got");
        assert_eq!(download(&url, &sum, 100, &to, || false, |_| ()).unwrap_err().code(), "network");
        assert!(!to.exists() && !to.with_extension("part").exists());
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn the_proxy_file_is_read() {
        let env = parse_env("unset all_proxy\nexport http_proxy='http://u:p'\\''w@h:1'\n");
        assert_eq!(env, [("http_proxy".to_string(), "http://u:p'w@h:1".to_string())]);
    }
}
