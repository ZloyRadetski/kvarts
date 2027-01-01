//! Archives: looking inside, taking things out, packing.
//!
//! An archive is shown as a folder: `/x/photos.zip/2024/a.jpg` is a path like any other, `at` finds the archive in it.
//! Nothing is unpacked to look around; a file somebody opens is taken out alone, into a private cache.
//! The work is done by `bsdtar` (libarchive: part of every Arch system, reads and writes all common formats and refuses
//! names that lead out of the folder). `7z` steps in for what libarchive cannot do, encrypted archives above all.
use crate::{copy, fs};
use kvarts_config::i18n::tr;
use kvarts_proto::{FileEntry, FileMeta, FileProps};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsStr,
    io::{Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Entered by a double click
pub const OPENED: &[&str] = &[
    "zip", "7z", "rar", "tar", "tgz", "txz", "tbz", "tbz2", "tzst", "gz", "xz", "zst", "bz2", "lz4", "lz", "lzma", "cab", "iso", "lha", "lzh",
    "cpio", "001",
];
/// Archives by their build, but with programs of their own: the menu offers to look inside
pub const INSIDE: &[&str] = &[
    "jar", "apk", "cbz", "cbr", "cb7", "cbt", "deb", "rpm", "epub", "xpi", "whl", "docx", "xlsx", "pptx", "odt", "ods", "odp",
];
/// What can be made
pub const PACK: &[&str] = &["zip", "7z", "tar.gz", "tar.zst", "tar.xz"];
/// One packed file, unless there is a tar in it
const SINGLE: &[&str] = &["gz", "xz", "zst", "bz2", "lz4", "lz", "lzma"];

const MAX_LISTED: usize = 500_000;
const MAX_LIST_BYTES: u64 = 128 << 20;
/// The most that is taken out of an archive to open something in it, and to preview it
pub const TO_OPEN: u64 = 4 << 30;
const TO_PREVIEW: u64 = 64 << 20;
/// and to give files to other programs through the clipboard
pub const TO_COPY: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// `wrong`: there was a password, and it does not fit
    Locked { archive: PathBuf, wrong: bool },
    Stopped,
    Other(String),
}

impl From<String> for Fail {
    fn from(e: String) -> Self {
        Fail::Other(e)
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        Fail::Other(e.to_string())
    }
}

impl Fail {
    pub fn text(self) -> String {
        match self {
            Fail::Locked { .. } => tr("The archive is protected with a password"),
            Fail::Stopped => String::new(),
            Fail::Other(e) => e,
        }
    }
}

// ---- Names ----------------------------------------------------------------------------------------------------

fn ext(name: &str) -> String {
    name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

pub fn is_archive(name: &str) -> bool {
    let e = ext(name);
    if e == "001" {
        return matches!(ext(&name[..name.len() - 4]).as_str(), "7z" | "zip" | "rar");
    }
    OPENED.contains(&e.as_str()) || INSIDE.contains(&e.as_str())
}

/// The name without everything that says "archive", in its own letter case
pub fn stem(name: &str) -> &str {
    if !is_archive(name) {
        return name;
    }
    let short = &name[..name.len() - ext(name).len() - 1];
    let inner = ext(short);
    if inner == "tar" || (ext(name) == "001" && is_archive(short)) { &short[..short.len() - inner.len() - 1] } else { short }
}

fn is_single(name: &str) -> bool {
    SINGLE.contains(&ext(name).as_str()) && ext(stem_once(name)) != "tar"
}

fn stem_once(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// A name from an archive as a relative path; None: it leads out of the folder it would be unpacked into
fn clean(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    (!parts.is_empty() && !parts.contains(&"..")).then(|| parts.join("/"))
}

// ---- Running a program ----------------------------------------------------------------------------------------

/// Called while a program runs with the bytes it has read so far and its process group; answers `true` to stop it
pub type Tick<'a> = dyn FnMut(u64, i32) -> bool + 'a;

pub struct Out {
    pub ok: bool,
    pub out: Vec<u8>,
    pub err: String,
}

pub fn has(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// A program that cannot ask anything: no input, no terminal
pub fn quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    // SAFETY: setsid is async-signal-safe
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    c
}

fn read_of(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/io"))
        .ok()
        .and_then(|t| t.lines().next()?.strip_prefix("rchar: ")?.trim().parse().ok())
        .unwrap_or(0)
}

/// `input` goes to its stdin, never to the command line, where every program could read it
pub fn run(cmd: &mut Command, input: Option<&str>, tick: &mut Tick) -> Result<Out, Fail> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { missing(&program) } else { Fail::Other(format!("{program}: {e}")) })?;
    let group = child.id() as i32;
    if let (Some(text), Some(mut to)) = (input, child.stdin.take()) {
        let _ = to.write_all(format!("{text}\n").as_bytes());
    }
    fn drain(from: Option<impl Read + Send + 'static>, most: u64) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut buf = vec![];
            if let Some(mut f) = from {
                let _ = (&mut f).take(most).read_to_end(&mut buf);
                let _ = std::io::copy(&mut f, &mut std::io::sink());
            }
            buf
        })
    }
    let (out, err) = (drain(child.stdout.take(), MAX_LIST_BYTES), drain(child.stderr.take(), 64 << 10));
    let mut pause = Duration::from_millis(4);
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break Some(st);
        }
        if tick(read_of(child.id()), group) {
            // SAFETY: the group was made by our own child, which has not been waited for yet
            unsafe { libc::kill(-group, libc::SIGKILL) };
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(80));
    };
    let (out, err) = (out.join().unwrap_or_default(), String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned());
    status.map(|s| Out { ok: s.success(), out, err }).ok_or(Fail::Stopped)
}

pub fn missing(program: &str) -> Fail {
    Fail::Other(tr("This needs the program {name}, which is not installed").replace("{name}", program))
}

/// The line that says what went wrong, without the name of the program
pub fn reason(err: &str) -> String {
    if err.contains("annot open the file as") || err.contains("Unrecognized archive format") || err.contains("mtree") {
        return tr("This file is damaged or is not an archive");
    }
    let line = err.lines().map(str::trim).find(|l| !l.is_empty() && !l.contains("Error exit delayed")).unwrap_or_default();
    line.trim_start_matches("bsdtar: ").trim_start_matches("bsdcat: ").trim_start_matches("ERROR: ").chars().take(200).collect()
}

// ---- What is inside -------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    /// where a link leads, as written in it
    pub link: Option<String>,
    /// a second name of another file in the archive
    hard: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum Engine {
    /// with the code page of file names, for a zip that does not say it
    Tar(Option<&'static str>),
    Seven,
    Single,
    #[default]
    Unknown,
}

#[derive(Debug, Default)]
pub struct Index {
    entries: BTreeMap<String, Entry>,
    engine: Engine,
    secret: bool,
}

impl Index {
    fn add(&mut self, name: &str, e: Entry) {
        let Some(name) = clean(name) else { return };
        // folders are often only implied by what is in them
        let mut up = name.as_str();
        while let Some((parent, _)) = up.rsplit_once('/') {
            if self.entries.get(parent).is_some_and(|p| p.is_dir) {
                break;
            }
            self.entries.insert(parent.into(), Entry { is_dir: true, mtime: e.mtime, ..Entry::default() });
            up = parent;
        }
        self.entries.insert(name, e);
    }

    pub fn get(&self, inner: &str) -> Option<&Entry> {
        self.entries.get(inner)
    }

    /// Everything under a folder, by the path inside that folder; "" is the archive itself
    pub fn under<'a>(&'a self, inner: &str) -> impl Iterator<Item = (&'a str, &'a Entry)> {
        let prefix = if inner.is_empty() { String::new() } else { format!("{inner}/") };
        let cut = prefix.len();
        self.entries.range(prefix.clone()..).take_while(move |(k, _)| k.starts_with(&prefix)).map(move |(k, e)| (&k[cut..], e))
    }

    pub fn is_dir(&self, inner: &str) -> bool {
        inner.is_empty() || self.get(inner).is_some_and(|e| e.is_dir)
    }

    fn size(&self, inner: &str) -> u64 {
        self.get(inner).map_or(0, |e| e.size) + if self.is_dir(inner) { self.under(inner).map(|(_, e)| e.size).sum() } else { 0 }
    }

    /// Follows links that stay inside
    fn follow(&self, inner: &str) -> Option<String> {
        let mut at = inner.to_string();
        for _ in 0..8 {
            let e = self.get(&at)?;
            let Some(to) = &e.link else { return Some(at) };
            if e.hard {
                at = clean(to)?;
                continue;
            }
            if to.starts_with('/') {
                return None;
            }
            let mut parts: Vec<&str> = at.split('/').collect();
            parts.pop();
            for p in to.split('/') {
                match p {
                    "" | "." => {}
                    ".." => {
                        parts.pop()?;
                    }
                    p => parts.push(p),
                }
            }
            at = parts.join("/");
        }
        None
    }
}

/// `bsdtar` writes what cannot be printed as `\n`, `\\` or `\ooo`
fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        let octal = b.get(i + 1..i + 4).filter(|o| o.iter().all(|c| (b'0'..=b'7').contains(c)));
        if let Some(o) = octal {
            out.push(o.iter().fold(0u32, |n, c| n * 8 + (c - b'0') as u32) as u8);
            i += 4;
            continue;
        }
        out.push(match b[i + 1] {
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'a' => 7,
            b'b' => 8,
            b'v' => 11,
            b'f' => 12,
            c => c,
        });
        i += 2;
    }
    out
}

fn local_time(year: i32, month: i32, day: i32, hour: i32, min: i32) -> i64 {
    // SAFETY: a zeroed tm is valid, mktime only reads and normalises it
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_isdst) = (year - 1900, month - 1, day, hour, min, -1);
        libc::mktime(&mut t)
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "Dec 24 02:56" (within half a year, the year left out) or "Jan  1  1980"
fn list_time(s: &str, now: i64) -> i64 {
    let mut w = s.split_whitespace();
    let (Some(m), Some(d), Some(t)) = (w.next(), w.next(), w.next()) else { return 0 };
    let month = "JanFebMarAprMayJunJulAugSepOctNovDec".find(m).map_or(1, |i| i as i32 / 3 + 1);
    let day = d.parse().unwrap_or(1);
    match t.split_once(':') {
        None => local_time(t.parse().unwrap_or(1970), month, day, 0, 0),
        Some((h, min)) => {
            let this = 1970 + (now / 31_556_952) as i32;
            let at = |y| local_time(y, month, day, h.parse().unwrap_or(0), min.parse().unwrap_or(0));
            (this - 1..=this + 1).map(at).min_by_key(|t| (t - now).abs()).unwrap_or(0)
        }
    }
}

/// One line of `bsdtar --numeric-owner -tvf`; the name still in bytes
fn list_line(line: &str, now: i64) -> Option<(Vec<u8>, Entry)> {
    let mut rest = line;
    let mut word = || {
        rest = rest.trim_start_matches(' ');
        let (w, r) = rest.split_once(' ')?;
        rest = r;
        Some(w)
    };
    let mode = word()?;
    for _ in 0..3 {
        word()?;
    }
    let size = word()?.parse().unwrap_or(0);
    let (time, name) = (rest.get(..12)?, rest.get(13..)?);
    let kind = mode.as_bytes()[0];
    let (name, link) = match kind {
        b'l' => name.split_once(" -> ").map_or((name, None), |(n, t)| (n, Some(t))),
        _ => name.split_once(" link to ").filter(|_| kind == b'h' || size == 0).map_or((name, None), |(n, t)| (n, Some(t))),
    };
    Some((
        unescape(name),
        Entry {
            is_dir: kind == b'd',
            size: if kind == b'd' { 0 } else { size },
            mtime: list_time(time, now),
            link: link.map(|l| String::from_utf8_lossy(&unescape(l)).into_owned()),
            hard: kind != b'l' && link.is_some(),
        },
    ))
}

/// `7z l -slt`: a block of "Key = value" for each entry, after a line of dashes
fn seven_list(text: &str) -> (Vec<(String, Entry)>, bool) {
    let mut secret = false;
    let mut out = vec![];
    let body = text.split_once("\n----------").map_or("", |(_, b)| b);
    for block in body.split("\n\n") {
        let get = |k: &str| block.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(" = ")).unwrap_or_default();
        let name = get("Path");
        if name.is_empty() {
            continue;
        }
        secret |= get("Encrypted") == "+";
        let n: Vec<i32> = get("Modified").split(['-', ' ', ':', '.']).take(5).filter_map(|x| x.parse().ok()).collect();
        let is_dir = get("Folder") == "+" || get("Attributes").starts_with('D');
        out.push((
            name.to_string(),
            Entry {
                is_dir,
                size: get("Size").parse().unwrap_or(0),
                mtime: if let [y, m, d, h, min] = n[..] { local_time(y, m, d, h, min) } else { 0 },
                link: Some(get("Symbolic Link")).filter(|l| !l.is_empty()).map(str::to_string),
                hard: false,
            },
        ));
    }
    (out, secret)
}

/// The code page a zip made by an old Windows program has its names in: the one of the user's language
fn code_page() -> &'static str {
    let lang = ["LC_ALL", "LC_CTYPE", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default();
    match lang.get(..2).unwrap_or_default() {
        "ru" | "uk" | "be" | "bg" => "CP866",
        "pl" | "cs" | "sk" | "hu" | "hr" | "sl" | "ro" => "CP852",
        "ja" => "CP932",
        "zh" => "CP936",
        "ko" => "CP949",
        "el" => "CP737",
        "tr" => "CP857",
        _ => "CP850",
    }
}

fn says_locked(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    ["passphrase", "password", "encrypt", "crypto codec"].iter().any(|w| e.contains(w))
}

static PASSWORDS: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

/// Kept in memory only, until the session ends or the password proves wrong
pub fn set_password(archive: &Path, password: Option<String>) {
    let mut all = PASSWORDS.lock().unwrap();
    let all = all.get_or_insert_default();
    match password {
        Some(p) => all.insert(archive.into(), p),
        None => all.remove(archive),
    };
}

fn password(archive: &Path) -> Option<String> {
    PASSWORDS.lock().unwrap().as_ref()?.get(archive).cloned()
}

/// `7z` with the password, when one is known. It asks only when it has to
fn seven(file: &Path, args: &[&OsStr], keep_out: bool, tick: &mut Tick) -> Result<Out, Fail> {
    let mut cmd = quiet("7z");
    cmd.args(args);
    if keep_out {
        cmd.stdout(Stdio::piped());
    }
    let pass = password(file);
    let done = run(&mut cmd, Some(pass.as_deref().unwrap_or_default()), tick)?;
    if !done.ok && says_locked(&format!("{}{}", done.err, String::from_utf8_lossy(&done.out[..done.out.len().min(4096)]))) {
        set_password(file, None);
        return Err(Fail::Locked { archive: file.into(), wrong: pass.is_some() });
    }
    Ok(done)
}

fn tar_lines(file: &Path, page: Option<&str>, tick: &mut Tick) -> Result<Out, Fail> {
    let mut cmd = quiet("bsdtar");
    if let Some(p) = page {
        cmd.args(["--options", &format!("zip:hdrcharset={p}")]);
    }
    run(cmd.args(["--numeric-owner", "-tvvf"]).arg(file).stdout(Stdio::piped()), None, tick)
}

/// the line `bsdtar -tvv` ends with
const FORMAT: &str = "Archive Format: ";

/// Whether the (packed) file starts like a tar: the sum in its first header fits, or it is an empty one
fn is_tar(file: &Path) -> bool {
    let Ok(mut child) = quiet("bsdcat").arg(file).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let mut head = [0u8; 512];
    let read = child.stdout.take().is_some_and(|mut o| o.read_exact(&mut head).is_ok());
    let _ = child.kill();
    let _ = child.wait();
    let sum: u32 = head.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { u32::from(*b) }).sum();
    let said = String::from_utf8_lossy(&head[148..156]).trim_matches(['\0', ' ']).to_string();
    read && (head == [0; 512] || u32::from_str_radix(&said, 8) == Ok(sum))
}

fn read_index(file: &Path, tick: &mut Tick) -> Result<Index, Fail> {
    let meta = std::fs::metadata(file).map_err(|e| copy::about(file, e))?;
    let name = name_of(file);
    let mut ix = Index::default();
    if is_single(&name) {
        ix.engine = Engine::Single;
        // only xz and friends know the unpacked size, and only gz says it cheaply (its last 4 bytes)
        ix.add(stem(&name), Entry { mtime: meta.mtime(), ..Entry::default() });
        return Ok(ix);
    }
    let split = ext(&name) == "001";
    let mut done = if split { Out { ok: false, out: vec![], err: String::new() } } else { tar_lines(file, None, tick)? };
    let mut page = None;
    let now = now();
    let parse = |out: &[u8]| -> Vec<(Vec<u8>, Entry)> {
        String::from_utf8_lossy(out).lines().filter(|l| !l.starts_with(FORMAT)).take(MAX_LISTED).filter_map(|l| list_line(l, now)).collect()
    };
    let mut lines = parse(&done.out);
    if done.ok && ext(&name) != "tar" && lines.iter().any(|(n, _)| std::str::from_utf8(n).is_err()) {
        page = Some(code_page());
        let again = tar_lines(file, page, tick)?;
        if again.ok {
            lines = parse(&again.out);
            done = again;
        } else {
            page = None;
        }
    }
    // A text that libarchive takes for a list of files on this computer: unpacking it would copy them in
    // (`contents=/home/…`). It is never what an archive is.
    if String::from_utf8_lossy(&done.out).lines().last().is_some_and(|l| l.starts_with(FORMAT) && l.contains(": mtree")) {
        done.ok = false;
        lines.clear();
    }
    if done.ok || (!lines.is_empty() && !has("7z")) {
        ix.engine = Engine::Tar(page);
        for (n, e) in lines {
            ix.add(&String::from_utf8_lossy(&n), e);
        }
        return Ok(ix);
    }
    if !has("7z") {
        return Err(if split || says_locked(&done.err) { missing("7z") } else { Fail::Other(reason(&done.err)) });
    }
    let args = ["l", "-slt", "-sccUTF-8", "--"].map(OsStr::new);
    let listed = seven(file, &[&args[..], &[file.as_os_str()]].concat(), true, tick)?;
    if !listed.ok {
        let why = reason(&done.err);
        return Err(Fail::Other(if why.is_empty() { tr("This file is damaged or is not an archive") } else { why }));
    }
    let (entries, secret) = seven_list(&String::from_utf8_lossy(&listed.out));
    ix.engine = Engine::Seven;
    ix.secret = secret || password(file).is_some();
    for (n, e) in entries.into_iter().take(MAX_LISTED) {
        ix.add(&n, e);
    }
    Ok(ix)
}

type Stamp = (PathBuf, i64, i64, u64);

fn stamp(file: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(file).ok()?;
    Some((file.into(), m.mtime(), m.mtime_nsec(), m.len()))
}

const MAX_CACHED_INDEXES: usize = 6;
const MAX_CACHED_ENTRIES: usize = 100_000;
const INDEX_TTL: std::time::Duration = std::time::Duration::from_secs(300);

static INDEXES: Mutex<Vec<(Stamp, std::time::Instant, Arc<Index>)>> = Mutex::new(vec![]);

fn known(file: &Path) -> Option<Arc<Index>> {
    let s = stamp(file)?;
    let mut all = INDEXES.lock().unwrap();
    all.retain(|(_, at, _)| at.elapsed() < INDEX_TTL);
    let pos = all.iter().position(|(k, _, _)| *k == s)?;
    all[pos].1 = std::time::Instant::now();
    Some(all[pos].2.clone())
}

fn index(file: &Path, tick: &mut Tick) -> Result<Arc<Index>, Fail> {
    if let Some(i) = known(file) {
        return Ok(i);
    }
    let made = Arc::new(read_index(file, tick)?);
    if let Some(s) = stamp(file) {
        let mut all = INDEXES.lock().unwrap();
        all.retain(|(k, at, _)| k.0 != file && at.elapsed() < INDEX_TTL);
        all.insert(0, (s, std::time::Instant::now(), made.clone()));
        let mut total = 0usize;
        let mut keep = 0usize;
        for (_, _, ix) in all.iter() {
            let n = ix.entries.len().max(1);
            if keep > 0 && (keep >= MAX_CACHED_INDEXES || total + n > MAX_CACHED_ENTRIES) {
                break;
            }
            total += n;
            keep += 1;
        }
        all.truncate(keep);
    }
    Ok(made)
}

// ---- A path that goes through an archive ----------------------------------------------------------------------

/// The first archive on the path and what comes after it. Cheap: nothing is read for a path without an archive's name
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let mut at = PathBuf::new();
    let mut parts = path.components();
    while let Some(c) = parts.next() {
        at.push(c);
        if let Component::Normal(n) = c
            && n.to_str().is_some_and(is_archive)
            && std::fs::metadata(&at).is_ok_and(|m| m.is_file())
        {
            return Some((at, parts.as_path().to_string_lossy().into_owned()));
        }
    }
    None
}

/// Is this something in an archive (and not the archive itself)?
pub fn inside(path: &str) -> bool {
    split(&fs::expand_tilde(path)).is_some_and(|(_, inner)| !inner.is_empty())
}

pub struct At {
    /// the archive on the disk: for one inside another, its copy in the cache
    pub file: PathBuf,
    /// the archive as the user sees it
    pub shown: PathBuf,
    /// the path in it; "" is the archive itself
    pub inner: String,
    pub index: Arc<Index>,
}

/// `into`: a path that ends with an archive means its contents, not the file. None: an ordinary path
pub fn at(path: &str, into: bool, tick: &mut Tick) -> Option<Result<At, Fail>> {
    let (file, inner) = split(&fs::expand_tilde(path))?;
    if inner.is_empty() && !into {
        return None;
    }
    Some(walk(file, inner, into, tick))
}

fn walk(file: PathBuf, inner: String, into: bool, tick: &mut Tick) -> Result<At, Fail> {
    let mut at = At { shown: file.clone(), index: index(&file, tick)?, file, inner };
    for _ in 0..8 {
        let mut ends: Vec<usize> = at.inner.match_indices('/').map(|(i, _)| i).collect();
        if into {
            ends.push(at.inner.len());
        }
        let nested = ends.into_iter().find(|&i| {
            let p = &at.inner[..i];
            is_archive(p.rsplit('/').next().unwrap_or(p)) && at.index.get(p).is_some_and(|e| !e.is_dir)
        });
        let Some(end) = nested else { return Ok(at) };
        let (own, rest) = (at.inner[..end].to_string(), at.inner[end..].trim_start_matches('/').to_string());
        let file = take_out(&at, std::slice::from_ref(&own), TO_OPEN, tick)?.remove(0);
        at = At { shown: at.shown.join(&own), index: index(&file, tick)?, file, inner: rest };
    }
    Ok(at)
}

// ---- Taking things out ----------------------------------------------------------------------------------------

/// Names are patterns for `bsdtar`
fn literal(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Folders their owner cannot enter could be neither moved into place nor cleaned up
fn open_folders(dir: &Path) {
    let Ok(m) = dir.symlink_metadata() else { return };
    if m.mode() & 0o700 != 0o700 {
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(m.mode() & 0o777 | 0o700));
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            open_folders(&e.path());
        }
    }
}

/// Unpack into the empty folder `to`; `names` empty: everything
pub fn unpack(file: &Path, names: &[String], to: &Path, tick: &mut Tick) -> Result<(), Fail> {
    let name = name_of(file);
    // reading the contents of a big tar first would take as long as unpacking it
    let quick = !name.to_ascii_lowercase().contains(".tar") && !ext(&name).starts_with('t');
    let how = match known(file) {
        Some(i) => Some(i),
        None if quick || !names.is_empty() || !is_tar(file) => Some(index(file, tick)?),
        None => None,
    };
    let engine = how.as_ref().map_or(Engine::Tar(None), |i| i.engine.clone());
    let mut names = names.to_vec();
    if let Some(i) = &how {
        // a second name needs the first one beside it
        let firsts: Vec<String> = names.iter().filter_map(|n| i.get(n)).filter(|e| e.hard).filter_map(|e| clean(e.link.as_deref()?)).collect();
        names.extend(firsts);
    }
    let result = match engine {
        Engine::Single => return single(file, &to.join(stem(&name)), u64::MAX, tick),
        Engine::Seven => seven_out(file, &names, to, tick),
        Engine::Tar(page) => {
            let mut cmd = quiet("bsdtar");
            if let Some(p) = page {
                cmd.args(["--options", &format!("zip:hdrcharset={p}")]);
            }
            cmd.arg("-xf").arg(file).arg("-C").arg(to).arg("--").args(names.iter().map(|n| literal(n)));
            let done = run(&mut cmd, None, tick)?;
            if done.ok {
                Ok(())
            } else if !names.is_empty() && done.err.contains("Not found in archive") {
                // written in the archive in a way of its own ("/a", ".//a"): the caller finds it among everything
                let mut all = quiet("bsdtar");
                let done = run(all.arg("-xf").arg(file).arg("-C").arg(to), None, tick)?;
                if done.ok { Ok(()) } else { Err(Fail::Other(reason(&done.err))) }
            } else if ext(&name).starts_with('t') || name.contains(".tar.") {
                Err(Fail::Other(reason(&done.err)))
            } else if !has("7z") {
                Err(if says_locked(&done.err) { missing("7z") } else { Fail::Other(reason(&done.err)) })
            } else if says_locked(&done.err) && password(file).is_none() {
                Err(Fail::Locked { archive: file.into(), wrong: false })
            } else {
                open_folders(to);
                for c in copy::children(to)? {
                    copy::remove_any(&c)?;
                }
                seven_out(file, &names, to, tick)
            }
        }
        Engine::Unknown => Err(damaged()),
    };
    open_folders(to);
    result
}

fn seven_out(file: &Path, names: &[String], to: &Path, tick: &mut Tick) -> Result<(), Fail> {
    let mut args: Vec<std::ffi::OsString> = ["x", "-y", "-bd", "-bso0", "-spd", "-sccUTF-8"].map(Into::into).to_vec();
    let mut dir = std::ffi::OsString::from("-o");
    dir.push(to);
    args.push(dir);
    args.extend(names.iter().map(|n| format!("-i!{n}").into()));
    args.push("--".into());
    args.push(file.into());
    let refs: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    let done = seven(file, &refs, false, tick)?;
    if done.ok { Ok(()) } else { Err(Fail::Other(reason(&done.err))) }
}

fn single(file: &Path, to: &Path, most: u64, tick: &mut Tick) -> Result<(), Fail> {
    let target = std::fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(|e| copy::about(to, e))?;
    let mut big = false;
    let done = run(quiet("bsdcat").arg(file).stdout(target.try_clone()?), None, &mut |n, g| {
        big |= target.metadata().is_ok_and(|m| m.len() > most);
        big || tick(n, g)
    });
    if big {
        return Err(too_big());
    }
    let done = done?;
    if done.ok { Ok(()) } else { Err(Fail::Other(reason(&done.err))) }
}

fn too_big() -> Fail {
    Fail::Other(tr("Too big to open from inside the archive: extract it first"))
}

fn cache_root(secret: bool) -> PathBuf {
    // what a password protects does not go to the disk
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|_| secret).map(PathBuf::from);
    let cache = || std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map_or_else(|| fs::home_dir().join(".cache"), PathBuf::from);
    runtime.unwrap_or_else(cache).join("kvarts/archive")
}

/// Nothing taken out in an earlier session is still open
pub fn forget_cache() {
    for secret in [false, true] {
        let dir = cache_root(secret);
        if dir.is_dir() {
            open_folders(&dir);
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Where an entry lies in the folder it was unpacked into; never through a link the archive has put there
pub fn unpacked(dir: &Path, name: &str) -> Result<PathBuf, Fail> {
    let mut at = dir.to_path_buf();
    let mut parts = name.split('/').peekable();
    while let Some(p) = parts.next() {
        at.push(p);
        let there = at.symlink_metadata().is_ok_and(|m| parts.peek().is_none() || m.is_dir());
        if !there || matches!(p, ".." | "" | ".") {
            return Err(damaged());
        }
    }
    Ok(at)
}

fn damaged() -> Fail {
    Fail::Other(tr("This file is damaged or is not an archive"))
}

/// Copies of these entries in the cache, made when they are not there yet; each stands alone in a folder of its own.
/// The files are read-only: a change would not get back into the archive.
pub fn take_out(at: &At, names: &[String], most: u64, tick: &mut Tick) -> Result<Vec<PathBuf>, Fail> {
    static ONE: Mutex<()> = Mutex::new(());
    if names.iter().map(|n| at.index.size(n)).sum::<u64>() > most {
        return Err(too_big());
    }
    let s = stamp(&at.file).ok_or_else(|| Fail::Other(tr("The archive is gone")))?;
    let hash = |v: &dyn Fn(&mut std::hash::DefaultHasher)| {
        use std::hash::Hasher;
        let mut h = std::hash::DefaultHasher::new();
        v(&mut h);
        format!("{:016x}", h.finish())
    };
    use std::hash::Hash;
    let cache = cache_root(at.index.secret || password(&at.file).is_some());
    let root = cache.join(hash(&|h| s.hash(h)));
    let place = |n: &String| root.join(hash(&|h| n.hash(h))).join(n.rsplit('/').next().unwrap_or(n));
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let absent: Vec<String> = names.iter().filter(|n| !copy::exists(&place(n))).cloned().collect();
    if !absent.is_empty() {
        std::fs::create_dir_all(&root).map_err(|e| copy::about(&root, e))?;
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o700))?;
        let part = Scratch(copy::temp_in(&root));
        std::fs::create_dir(&part.0)?;
        if at.index.engine == Engine::Single {
            single(&at.file, &part.0.join(&absent[0]), most, tick)?;
        } else {
            unpack(&at.file, &absent, &part.0, tick)?;
        }
        for n in &absent {
            let (from, to) = (unpacked(&part.0, n)?, place(n));
            std::fs::create_dir_all(to.parent().unwrap_or(&root))?;
            read_only(&from);
            copy::rename_new(&from, &to)?;
        }
    }
    Ok(names.iter().map(place).collect())
}

fn read_only(p: &Path) {
    let Ok(m) = p.symlink_metadata() else { return };
    if m.is_dir() {
        for c in copy::children(p).unwrap_or_default() {
            read_only(&c);
        }
    } else if m.is_file() {
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.mode() & 0o555 | 0o400));
    }
}

/// The path of a real copy of something in an archive; any other path as it is
pub fn real(path: &str, most: u64) -> Result<String, Fail> {
    let Some(at) = at(path, false, &mut |_, _| false) else { return Ok(path.into()) };
    let at = at?;
    if at.inner.is_empty() {
        return Ok(at.file.display().to_string());
    }
    let inner = at.index.follow(&at.inner).ok_or_else(|| Fail::Other(tr("The link leads out of the archive")))?;
    Ok(take_out(&at, &[inner], most, &mut |_, _| false)?[0].display().to_string())
}

/// The same for many: whole folders too, as other programs would get them
pub fn real_all(paths: &[String], most: u64) -> Result<Vec<String>, Fail> {
    let mut out = vec![];
    let mut from: Option<(At, Vec<String>)> = None;
    for p in paths {
        match at(p, false, &mut |_, _| false) {
            Some(a) if !inside(p) => drop(a),
            None => {}
            Some(a) => {
                let a = a?;
                let name = a.inner.clone();
                match &mut from {
                    Some((f, names)) if f.file == a.file => names.push(name),
                    Some(_) => return Err(too_big()),
                    None => from = Some((a, vec![name])),
                }
                continue;
            }
        }
        out.push(p.clone());
    }
    if let Some((a, names)) = from {
        out.extend(take_out(&a, &names, most, &mut |_, _| false)?.iter().map(|p| p.display().to_string()));
    }
    Ok(out)
}

/// The archive file at a path, taken out first if it lies in another archive
pub fn file_of(path: &str, tick: &mut Tick) -> Result<PathBuf, Fail> {
    match split(&fs::expand_tilde(path)) {
        Some((file, inner)) if !inner.is_empty() => {
            let at = walk(file, inner, false, tick)?;
            let name = at.inner.clone();
            Ok(take_out(&at, &[name], TO_OPEN, tick)?.remove(0))
        }
        _ => Ok(fs::expand_tilde(path)),
    }
}

/// Removes the folder with whatever is left in it, however the work ends
pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        open_folders(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---- Packing --------------------------------------------------------------------------------------------------

/// Pack into the new file `to`. Names of the user, access lists and extended attributes (a browser keeps the
/// address a file came from there) stay out of it.
pub fn pack(paths: &[PathBuf], to: &Path, format: &str, tick: &mut Tick) -> Result<(), Fail> {
    let kind: &[&str] = match format {
        "zip" => &["--format", "zip"],
        "7z" => &["--format", "7zip"],
        "tar.gz" => &["--format", "pax", "--gzip"],
        "tar.zst" => &["--format", "pax", "--zstd", "--options", "zstd:threads=0"],
        "tar.xz" => &["--format", "pax", "--xz", "--options", "xz:threads=0"],
        _ => return Err(Fail::Other(tr("Unknown kind of archive"))),
    };
    let mut cmd = quiet("bsdtar");
    cmd.arg("-cf").arg(to).args(kind).args(["--uname", "", "--gname", "", "--no-xattrs", "--no-acls", "--no-fflags"]);
    let names: Vec<_> = paths.iter().filter_map(|p| p.file_name()).collect();
    let twice = names.iter().enumerate().any(|(i, n)| names[..i].contains(n));
    let aside = Scratch(copy::temp_in(&std::env::temp_dir()));
    if twice {
        // files of one name from different folders: packed through links with names of their own
        std::fs::create_dir(&aside.0)?;
        for p in paths {
            let link = crate::ops::unique_dest(&aside.0, &name_of(p));
            std::os::unix::fs::symlink(p, &link)?;
        }
        cmd.arg("-H").arg("-C").arg(&aside.0);
        for c in copy::children(&aside.0)? {
            cmd.arg(operand(c.file_name().unwrap_or_default()));
        }
    } else {
        let mut dir = None;
        for p in paths {
            let (Some(up), Some(name)) = (p.parent(), p.file_name()) else { continue };
            if dir != Some(up) {
                cmd.arg("-C").arg(up);
                dir = Some(up);
            }
            cmd.arg(operand(name));
        }
    }
    let done = run(&mut cmd, None, tick)?;
    if done.ok { Ok(()) } else { Err(Fail::Other(reason(&done.err))) }
}

/// `@name` would mean "the contents of the archive name", `-name` an option
fn operand(name: &OsStr) -> std::ffi::OsString {
    let mut out = std::ffi::OsString::new();
    if matches!(name.as_bytes().first(), Some(b'@' | b'-')) {
        out.push("./");
    }
    out.push(name);
    out
}

// ---- Shown as a folder ----------------------------------------------------------------------------------------

fn entry(at: &At, inner: &str, name: String, e: &Entry) -> FileEntry {
    let x = if e.is_dir { String::new() } else { ext(inner.rsplit('/').next().unwrap_or(inner)) };
    let (kind, mime, icon) = fs::classify(&x, e.is_dir);
    FileEntry {
        hidden: name.rsplit('/').next().is_some_and(|n| n.starts_with('.')),
        name,
        path: at.shown.join(inner).display().to_string(),
        kind: kind.into(),
        is_dir: e.is_dir,
        is_symlink: e.link.is_some() && !e.hard,
        size: e.size,
        mtime: e.mtime,
        ext: x,
        mime: mime.into(),
        icon: icon.into(),
        thumb: String::new(),
        tags: vec![],
    }
}

/// The entries of the folder `at` is, unsorted; with `deep`, everything below whose name has `query` in it
pub fn list(at: &At, query: &str, deep: bool, hidden: bool) -> Vec<FileEntry> {
    let q = query.trim().to_lowercase();
    let full = |rel: &str| if at.inner.is_empty() { rel.to_string() } else { format!("{}/{rel}", at.inner) };
    let last = |rel: &str| rel.rsplit('/').next().unwrap_or(rel).to_lowercase();
    at.index
        .under(&at.inner)
        .filter(|(rel, _)| (deep && !q.is_empty()) || !rel.contains('/'))
        .filter(|(rel, _)| q.is_empty() || last(rel).contains(&q))
        .filter(|(rel, _)| hidden || !rel.split('/').any(|p| p.starts_with('.')))
        .map(|(rel, e)| entry(at, &full(rel), rel.to_string(), e))
        .collect()
}

/// For the menu of the path bar
pub fn subdirs(at: &At) -> Vec<String> {
    let names = at.index.under(&at.inner).filter(|(r, e)| e.is_dir && !r.contains('/') && !r.starts_with('.'));
    names.map(|(r, _)| r.to_string()).take(150).collect()
}

pub fn props(at: &At, path: &str) -> Result<FileProps, Fail> {
    let is_dir = at.index.is_dir(&at.inner);
    let e = at.index.get(&at.inner).cloned().unwrap_or_default();
    if !is_dir && !at.index.entries.contains_key(&at.inner) {
        return Err(Fail::Other(tr("No such file in the archive")));
    }
    let shown = entry(at, &at.inner, name_of(Path::new(path)), &Entry { is_dir, ..e.clone() });
    Ok(FileProps {
        name: shown.name,
        path: path.into(),
        kind: shown.kind,
        mime: shown.mime,
        is_dir,
        is_symlink: shown.is_symlink,
        symlink_target: e.link.unwrap_or_default(),
        size: e.size,
        total_size: at.index.size(&at.inner),
        item_count: if is_dir { at.index.under(&at.inner).count() as u64 } else { 0 },
        mtime: e.mtime,
        readable: true,
        ..FileProps::default()
    })
}

/// For the preview: a small file is taken out and looked at, anything else is described by the list of contents
pub fn inspect(at: &At, path: &str) -> FileMeta {
    let is_dir = at.index.is_dir(&at.inner);
    let e = at.index.get(&at.inner).cloned().unwrap_or_default();
    let shown = entry(at, &at.inner, name_of(Path::new(path)), &Entry { is_dir, ..e.clone() });
    let looked = matches!(shown.kind.as_str(), "image" | "text" | "audio" | "video") || is_archive(&shown.name);
    if !is_dir
        && looked
        && let Ok(copy) = real(path, TO_PREVIEW)
    {
        let mut m = crate::meta::inspect(&copy);
        m.mtime = e.mtime;
        return m;
    }
    FileMeta {
        path: path.into(),
        kind: shown.kind,
        is_dir,
        size: e.size,
        mtime: e.mtime,
        mime: shown.mime,
        item_count: if is_dir { at.index.under(&at.inner).filter(|(r, _)| !r.contains('/')).count() as u32 } else { 0 },
        ..FileMeta::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no(_: u64, _: i32) -> bool {
        false
    }

    fn dir(label: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kvarts-archive-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src/пустая")).unwrap();
        std::fs::create_dir_all(d.join("src/a [1]")).unwrap();
        std::fs::write(d.join("src/a [1]/Ёлка *.txt"), "tree").unwrap();
        std::fs::write(d.join("src/a [1]/other.txt"), "other").unwrap();
        std::fs::write(d.join("src/@list"), "at").unwrap();
        std::os::unix::fs::symlink("@list", d.join("src/link")).unwrap();
        d
    }

    #[test]
    fn names_say_what_is_an_archive() {
        for (n, s) in [("Фото.ZIP", "Фото"), ("a.tar.gz", "a"), ("a.b.tgz", "a.b"), ("log.txt.gz", "log.txt"), ("x.7z.001", "x"), ("a.png", "a.png"), (".zip", ".zip")] {
            assert_eq!(stem(n), s);
        }
        assert!(!is_archive("photo.001") && !is_archive("tar") && is_single("a.txt.xz") && !is_single("a.tar.xz"));
        assert_eq!(clean("./a//b/"), Some("a/b".into()));
        assert_eq!((clean("../a"), clean("a/../../b"), clean("./")), (None, None, None));
    }

    #[test]
    fn lists_are_read() {
        let now = local_time(2026, 12, 24, 3, 0);
        let (n, e) = list_line("lrwxrwxrwx  0 0      0           0 Dec 24 02:56 a b -> c", now).unwrap();
        assert_eq!((n.as_slice(), e.link.as_deref(), e.mtime), (&b"a b"[..], Some("c"), local_time(2026, 12, 24, 2, 56)));
        let (n, e) = list_line(r"-rw-r--r--  0 0      0          12 Jan  1  1980 \204\256\\x", now).unwrap();
        assert_eq!((n.as_slice(), e.size, e.mtime), (&b"\x84\xae\\x"[..], 12, local_time(1980, 1, 1, 0, 0)));
        let (all, secret) = seven_list("junk\nPath = z.7z\n----------\nPath = a/b.txt\nSize = 5\nModified = 2026-01-02 03:04:05.1\nAttributes = A\nEncrypted = +\n\nPath = a\nFolder = +\n");
        assert!(secret && all.len() == 2 && all[1].1.is_dir);
        assert_eq!((all[0].1.size, all[0].1.mtime), (5, local_time(2026, 1, 2, 3, 4)));
    }

    #[test]
    fn every_kind_is_packed_shown_and_unpacked() {
        let d = dir("kinds");
        let items = copy::children(&d.join("src")).unwrap();
        for f in PACK {
            let file = d.join(format!("Т.{f}"));
            pack(&items, &file, f, &mut no).unwrap();
            let path = file.display().to_string();
            assert!(at(&path, false, &mut no).is_none(), "the archive itself is a file");
            let root = at(&path, true, &mut no).unwrap().unwrap();
            let mut names: Vec<String> = list(&root, "", false, true).into_iter().map(|e| e.name).collect();
            names.sort();
            assert_eq!(names, ["@list", "a [1]", "link", "пустая"], "{f}");
            assert_eq!(list(&root, "ёлка", true, false)[0].name, "a [1]/Ёлка *.txt");

            // one file taken out, through a link too; it stands alone and cannot be changed
            for (n, text) in [("a [1]/Ёлка *.txt", "tree"), ("link", "at"), ("@list", "at")] {
                let copy = real(&format!("{path}/{n}"), TO_OPEN).unwrap();
                assert_eq!(std::fs::read_to_string(&copy).unwrap(), text, "{f} {n}");
                assert_eq!(copy::children(Path::new(&copy).parent().unwrap()).unwrap().len(), 1);
                assert_eq!(std::fs::metadata(copy).unwrap().mode() & 0o222, 0);
            }
            let out = d.join(format!("out-{f}"));
            std::fs::create_dir(&out).unwrap();
            unpack(&file, &[], &out, &mut no).unwrap();
            assert_eq!(std::fs::read_link(out.join("link")).unwrap(), Path::new("@list"));
            assert!(out.join("пустая").is_dir(), "{f}: an empty folder stays");
            assert_eq!(std::fs::read_to_string(out.join("a [1]/other.txt")).unwrap(), "other");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn one_name_from_two_folders_and_an_archive_in_an_archive() {
        let d = dir("nested");
        std::fs::create_dir(d.join("b")).unwrap();
        std::fs::write(d.join("b/@list"), "second").unwrap();
        pack(&[d.join("src/@list"), d.join("b/@list")], &d.join("in.zip"), "zip", &mut no).unwrap();
        pack(&[d.join("in.zip")], &d.join("out.tar.xz"), "tar.xz", &mut no).unwrap();
        let path = d.join("out.tar.xz/in.zip").display().to_string();
        let inner = at(&path, true, &mut no).unwrap().unwrap();
        let names: Vec<String> = list(&inner, "", false, false).into_iter().map(|e| e.path).collect();
        assert_eq!(names, [format!("{path}/@list"), format!("{path}/@list (1)")]);
        assert_eq!(std::fs::read_to_string(real(&names[1], TO_OPEN).unwrap()).unwrap(), "second");
        assert!(inside(&path) && !inside(&d.join("out.tar.xz").display().to_string()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_link_in_an_archive_does_not_lead_out() {
        let d = dir("evil");
        std::fs::create_dir(d.join("home")).unwrap();
        std::fs::write(d.join("home/x"), "mine").unwrap();
        std::os::unix::fs::symlink(d.join("home"), d.join("src/out")).unwrap();
        pack(&[d.join("src")], &d.join("e.tar.gz"), "tar.gz", &mut no).unwrap();
        let path = d.join("e.tar.gz/src/out").display().to_string();
        assert!(real(&path, TO_OPEN).is_err());
        assert!(unpacked(&d, "src/out/x").is_err() && unpacked(&d, "src/../home").is_err());
        assert!(d.join("home/x").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_text_that_names_files_of_this_computer_is_not_an_archive() {
        let d = dir("mtree");
        std::fs::write(d.join("mine"), "mine").unwrap();
        let text = format!("#mtree\ntaken type=file contents={}\n", d.join("mine").display());
        std::fs::write(d.join("a.zip"), &text).unwrap();
        std::fs::write(d.join("b.tar"), &text).unwrap();
        for name in ["a.zip", "b.tar"] {
            let to = d.join(format!("{name}-out"));
            std::fs::create_dir(&to).unwrap();
            assert_eq!(unpack(&d.join(name), &[], &to, &mut no), Err(damaged()), "{name}");
            assert!(!to.join("taken").exists(), "{name}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_password_is_asked_for_and_kept() {
        if !has("7z") {
            return;
        }
        let d = dir("secret");
        let arc = d.join("s.7z");
        let ok = quiet("7z").args(["a", "-mhe=on", "-ptop"]).arg(&arc).arg(d.join("src/@list").as_os_str()).status();
        assert!(ok.unwrap().success());
        let path = arc.display().to_string();
        let ask = |wrong| Some(Fail::Locked { archive: arc.clone(), wrong });
        assert_eq!(at(&path, true, &mut no).unwrap().err(), ask(false));
        set_password(&arc, Some("bad".into()));
        assert_eq!(at(&path, true, &mut no).unwrap().err(), ask(true));
        set_password(&arc, Some("top".into()));
        let shown = list(&at(&path, true, &mut no).unwrap().unwrap(), "", false, false);
        assert_eq!(std::fs::read_to_string(real(&shown[0].path, TO_OPEN).unwrap()).unwrap(), "at");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_running_program_can_be_stopped() {
        let started = std::time::Instant::now();
        assert_eq!(run(quiet("sleep").arg("30"), None, &mut |_, _| true).err(), Some(Fail::Stopped));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
