//! XDG Desktop Portal backends (`org.freedesktop.impl.portal.Screenshot` v2 and
//! `org.freedesktop.impl.portal.ScreenCast` v4) served by `kvarts-wmd`.
//!
//! Bus name: `org.freedesktop.impl.portal.desktop.kvarts.screen`
//! Object path: `/org/freedesktop/portal/desktop`
//! Replaces `xdg-desktop-portal-kde` for screenshots and screen sharing (Discord, OBS, browsers).

use crate::{cast, privacy, search, sight, thumbs, Shared};
use anyhow::{bail, Context, Result};
use kvarts_config::i18n::{fill, tr};
use kvarts_proto::{Frame, PickState, ScreenPickMode, ScreenPickResult, ScreencastKind, ShellCommand, ShellEvent, Shot};
use std::{
    collections::HashMap,
    io::Read,
    os::fd::{FromRawFd, OwnedFd},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
};
use zbus::{
    object_server::SignalEmitter,
    zvariant::{self, OwnedObjectPath, OwnedValue, Value},
};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.kvarts.screen";
pub const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
const SHOT_CAP: u64 = 128 * 1024 * 1024;
static SERIAL: AtomicU64 = AtomicU64::new(1);

// ---- ScreenPick IPC client (shell.sock) -------------------------------------

/// `app`: who will get the picture (`ScreenPickRequest::app`); `record`: `ScreenPickRequest::record`
pub async fn ask_screen_pick(modes: Vec<ScreenPickMode>, title: &str, freeze: String, app: Option<String>, record: bool) -> Option<ScreenPickResult> {
    let path = kvarts_ipc::runtime_dir().join("shell.sock");
    let stream = UnixStream::connect(&path).await.ok()?;
    let (read, mut write) = stream.into_split();
    let tag = format!("wmd-portal-{}", SERIAL.fetch_add(1, Ordering::Relaxed));
    let cmd = ShellCommand::ScreenPick { tag: tag.clone(), modes, title: title.to_string(), freeze, app, record };
    let mut line = serde_json::to_string(&cmd).ok()?;
    line.push('\n');
    write.write_all(line.as_bytes()).await.ok()?;
    let _ = write.flush().await;

    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(l)) = lines.next_line().await {
        let Ok(ev) = serde_json::from_str::<ShellEvent>(&l) else { continue };
        if let ShellEvent::ScreenPicked { tag: t, result, state } = ev {
            if t != tag {
                continue;
            }
            return if state == PickState::Accept { result } else { None };
        }
    }
    None
}

// ---- KWin ScreenShot2 capture -----------------------------------------------

async fn kwin_shot(conn: &zbus::Connection, method: &str, target: ShotTarget) -> Result<thumbs::Image> {
    kwin_shot_opts(conn, method, target, true).await
}

async fn kwin_shot_opts(conn: &zbus::Connection, method: &str, target: ShotTarget, native_res: bool) -> Result<thumbs::Image> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        bail!("pipe2: {}", std::io::Error::last_os_error());
    }
    let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    let reader = tokio::task::spawn_blocking(move || {
        let mut v = Vec::new();
        std::fs::File::from(read).take(SHOT_CAP + 1).read_to_end(&mut v).map(|_| v)
    });
    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("include-decoration", true.into());
    opts.insert("include-cursor", false.into());
    opts.insert("native-resolution", native_res.into());

    let fd = zvariant::Fd::from(&write);
    let reply = match target {
        ShotTarget::Workspace => {
            conn.call_method(Some("org.kde.KWin"), "/org/kde/KWin/ScreenShot2", Some("org.kde.KWin.ScreenShot2"), method, &(opts, fd)).await
        }
        ShotTarget::Output(name) => {
            conn.call_method(Some("org.kde.KWin"), "/org/kde/KWin/ScreenShot2", Some("org.kde.KWin.ScreenShot2"), method, &(name, opts, fd)).await
        }
        ShotTarget::Window(id) => {
            let uuid = if id.starts_with('{') { id } else { format!("{{{id}}}") };
            conn.call_method(Some("org.kde.KWin"), "/org/kde/KWin/ScreenShot2", Some("org.kde.KWin.ScreenShot2"), method, &(uuid, opts, fd)).await
        }
        ShotTarget::Area(x, y, w, h) => {
            conn.call_method(Some("org.kde.KWin"), "/org/kde/KWin/ScreenShot2", Some("org.kde.KWin.ScreenShot2"), method, &(x, y, w, h, opts, fd)).await
        }
    };
    drop(write);
    let info: HashMap<String, OwnedValue> = reply?.body().deserialize()?;
    let num = |k: &str| -> Result<u32> { info.get(k).and_then(|v| u32::try_from(v).ok()).with_context(|| format!("missing {k}")) };
    let (w, h, stride, format) = (num("width")?, num("height")?, num("stride")?, num("format")?);
    let raw = reader.await??;
    tokio::task::spawn_blocking(move || thumbs::convert_owned(raw, w, h, stride, format)).await?
}

enum ShotTarget {
    Workspace,
    Output(String),
    Window(String),
    Area(i32, i32, u32, u32),
}

fn shots_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("kvarts/shots")
}

fn crop_image(img: &thumbs::Image, x: i32, y: i32, w: i32, h: i32) -> thumbs::Image {
    let x0 = x.max(0).min(img.w as i32) as u32;
    let y0 = y.max(0).min(img.h as i32) as u32;
    let cw = (w.max(1) as u32).min(img.w.saturating_sub(x0)).max(1);
    let ch = (h.max(1) as u32).min(img.h.saturating_sub(y0)).max(1);
    let mut px = Vec::with_capacity((cw * ch * 4) as usize);
    let stride = (img.w * 4) as usize;
    for row in y0..(y0 + ch) {
        let start = row as usize * stride + (x0 * 4) as usize;
        let end = start + (cw * 4) as usize;
        if end <= img.px.len() {
            px.extend_from_slice(&img.px[start..end]);
        }
    }
    thumbs::Image { w: cw, h: ch, px }
}

async fn save_shot(img: thumbs::Image) -> Result<PathBuf> {
    let dir = shots_dir();
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let seq = SERIAL.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("shot-{ts}-{seq}.png"));
    let p = path.clone();
    tokio::task::spawn_blocking(move || {
        let r = thumbs::save_full_owned(&dir, &p, img);
        unsafe { libc::malloc_trim(0) };
        r
    })
    .await??;
    Ok(path)
}

// ---- Screenshot portal interface --------------------------------------------

struct ScreenshotPortal {
    conn: zbus::Connection,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl ScreenshotPortal {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    async fn screenshot(
        &self,
        _handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let interactive = options.get("interactive").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
        let (method, target) = if interactive {
            let Some(picked) = ask_screen_pick(
                vec![ScreenPickMode::Region, ScreenPickMode::Window, ScreenPickMode::Output],
                "Screenshot",
                String::new(),
                Some(app_id),
                false,
            )
            .await
            else {
                return (1, HashMap::new());
            };
            match picked {
                ScreenPickResult::Region { x, y, w, h, .. } => ("CaptureArea", ShotTarget::Area(x, y, w.max(1) as u32, h.max(1) as u32)),
                ScreenPickResult::Window { id, .. } => ("CaptureWindow", ShotTarget::Window(id)),
                ScreenPickResult::Output { name } => ("CaptureScreen", ShotTarget::Output(name)),
            }
        } else {
            ("CaptureWorkspace", ShotTarget::Workspace)
        };

        let img = match kwin_shot(&self.conn, method, target).await {
            Ok(i) => i,
            Err(e) => {
                eprintln!("kvarts-wmd: screenshot portal capture failed: {e:#}");
                return (2, HashMap::new());
            }
        };
        let path = match save_shot(img).await {
            Ok(p) => p,
            Err(e) => {
                eprintln!("kvarts-wmd: screenshot portal save failed: {e:#}");
                return (2, HashMap::new());
            }
        };
        let mut out = HashMap::new();
        if let Ok(v) = OwnedValue::try_from(Value::from(kvarts_proto::uri::of(&path))) {
            out.insert("uri".into(), v);
        }
        (0, out)
    }
}

// ---- ScreenCast portal + zkde_screencast_unstable_v1 ------------------------

fn screencast_modes(types: u32) -> Vec<ScreenPickMode> {
    let mut m = Vec::new();
    if types & 1 != 0 {
        m.push(ScreenPickMode::Output);
    }
    if types & 2 != 0 {
        m.push(ScreenPickMode::Window);
    }
    if m.is_empty() {
        m.extend([ScreenPickMode::Output, ScreenPickMode::Window]);
    }
    m
}

struct CastSession {
    types: u32,
    cursor_mode: u32,
    /// the stream and its place on the list of who is watching: they go together
    stream: Option<(cast::Stream, privacy::Listed)>,
}

type Sessions = Arc<Mutex<HashMap<String, CastSession>>>;

struct PortalSession {
    path: String,
    sessions: Sessions,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl PortalSession {
    async fn close(&self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        self.sessions.lock().unwrap().remove(&self.path);
        let _ = Self::closed(&emitter).await;
    }

    #[zbus(signal)]
    async fn closed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// End a session that its program did not close: the user stopped it, or the window or the monitor is gone.
/// The program learns it from `Closed`.
fn end_session(conn: zbus::Connection, sessions: &Sessions, path: OwnedObjectPath, rt: &tokio::runtime::Handle) {
    let gone = sessions.lock().unwrap().remove(path.as_str());
    if gone.is_none() {
        return;
    }
    drop(gone);
    rt.spawn(async move {
        if let Ok(i) = conn.object_server().interface::<_, PortalSession>(&path).await {
            let _ = PortalSession::closed(i.signal_emitter()).await;
        }
    });
}

struct ScreenCastPortal {
    conn: zbus::Connection,
    sessions: Sessions,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCastPortal {
    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        1 | 2 // MONITOR | WINDOW
    }

    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        1 | 2 | 4 // HIDDEN | EMBEDDED | METADATA
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }

    async fn create_session(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        _options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let key = session_handle.to_string();
        self.sessions.lock().unwrap().insert(key.clone(), CastSession { types: 1 | 2, cursor_mode: 2, stream: None });
        let _ = self
            .conn
            .object_server()
            .at(&session_handle, PortalSession { path: key, sessions: self.sessions.clone() })
            .await;
        (0, HashMap::new())
    }

    async fn select_sources(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        _app_id: String,
        options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let key = session_handle.to_string();
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&key) {
            if let Some(t) = options.get("types").and_then(|v| u32::try_from(v).ok()) {
                s.types = t;
            }
            if let Some(c) = options.get("cursor_mode").and_then(|v| u32::try_from(v).ok()) {
                s.cursor_mode = c;
            }
        }
        (0, HashMap::new())
    }

    async fn start(
        &self,
        _handle: OwnedObjectPath,
        session_handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        _options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let key = session_handle.to_string();
        let (types, cursor_mode) = match self.sessions.lock().unwrap().get(&key) {
            Some(s) => (s.types, s.cursor_mode),
            None => return (2, HashMap::new()),
        };

        let Some(picked) = ask_screen_pick(screencast_modes(types), "Share screen", String::new(), Some(app_id.clone()), false).await else {
            return (1, HashMap::new());
        };

        let end: Arc<dyn Fn() + Send + Sync> = {
            let (conn, sessions, path, rt) = (self.conn.clone(), self.sessions.clone(), session_handle.clone(), tokio::runtime::Handle::current());
            Arc::new(move || end_session(conn.clone(), &sessions, path.clone(), &rt))
        };
        let target = privacy::target(&picked);
        let on_closed = end.clone();
        let (cast::Opened { node, source_type: src_type, w, h }, active) = match cast::open(picked, cast::pointer_mode(cursor_mode), move || on_closed()).await {
            Ok(v) => v,
            Err(e) => {
                eprintln!("kvarts-wmd: screencast start failed: {e:#}");
                return (2, HashMap::new());
            }
        };

        match self.sessions.lock().unwrap().get_mut(&key) {
            Some(s) => s.stream = Some((active, privacy::add(ScreencastKind::Share, &app_id, target, Some(end)))),
            // closed while the user was choosing: nobody would ever end this stream
            None => return (2, HashMap::new()),
        }

        let mut props: HashMap<String, OwnedValue> = HashMap::new();
        if let Ok(v) = OwnedValue::try_from(Value::from(src_type)) {
            props.insert("source_type".into(), v);
        }
        if w > 0 && h > 0 {
            if let Ok(v) = OwnedValue::try_from(Value::from((w, h))) {
                props.insert("size".into(), v);
            }
        }
        let streams: Vec<(u32, HashMap<String, OwnedValue>)> = vec![(node, props)];
        let mut out = HashMap::new();
        if let Ok(v) = OwnedValue::try_from(Value::from(streams)) {
            out.insert("streams".into(), v);
        }
        (0, out)
    }
}

// ---- Kvarts own screenshot D-Bus API (/org/kvarts/Capture) ------

pub const CAPTURE_PATH: &str = "/org/kvarts/Capture";

fn timestamp_slug() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    // Format using `date` if available, else unix timestamp
    std::process::Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| secs.to_string())
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn xdg_user_dir(kind: &str, fallback_sub: &str) -> PathBuf {
    std::process::Command::new("xdg-user-dir")
        .arg(kind)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty() && Path::new(s).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(fallback_sub))
}

fn screenshots_dir() -> PathBuf {
    let base = xdg_user_dir("PICTURES", "Pictures");
    let sub = if base.file_name().and_then(|n| n.to_str()) == Some("Изображения") {
        "Скриншоты"
    } else {
        "Screenshots"
    };
    base.join(sub)
}

/// Box-average downscale by `factor` (e.g. 12) so the QML editor can draw crisp mosaic blur
/// without `Canvas.getImageData()`.
fn make_mosaic(img: &thumbs::Image, factor: u32) -> thumbs::Image {
    let f = factor.max(2);
    let w = (img.w / f).max(1);
    let h = (img.h / f).max(1);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy0 = y * img.h / h;
        let sy1 = ((y + 1) * img.h / h).max(sy0 + 1).min(img.h);
        for x in 0..w {
            let sx0 = x * img.w / w;
            let sx1 = ((x + 1) * img.w / w).max(sx0 + 1).min(img.w);
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = ((sy * img.w + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += img.px[i + c] as u32;
                    }
                    n += 1;
                }
            }
            px.extend(sum.map(|s| (s / n.max(1)) as u8));
        }
    }
    thumbs::Image { w, h, px }
}

fn notify(conn: &zbus::Connection, icon: &str, title: &str, body: &str) {
    tell(conn, icon, title, body, HashMap::new());
}

/// A shot was taken: the notification shows it, and a click on it leads to the file.
/// `kind`: see `kvarts_proto::Notification::kind`
fn notify_shot(conn: &zbus::Connection, kind: &'static str, path: &Path) {
    if !kvarts_config::Store::load().get_bool("capture.notify", true) {
        return;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (title, body) = if kind == "screenshot" { (tr("Screenshot saved"), name.as_ref()) } else { (tr("Screenshot copied"), "") };
    let hints = HashMap::from([
        ("x-kde-urls", Value::from(vec![kvarts_proto::uri::of(path)])),
        ("x-kvarts-kind", Value::from(kind)),
    ]);
    tell(conn, "camera-photo-symbolic", &title, body, hints);
}

fn tell(conn: &zbus::Connection, icon: &str, title: &str, body: &str, hints: HashMap<&'static str, Value<'static>>) {
    let conn = conn.clone();
    let (icon, title, body) = (icon.to_string(), title.to_string(), body.to_string());
    tokio::spawn(async move {
        let to = "org.freedesktop.Notifications";
        let args = ("Kvarts", 0u32, icon, title, body, Vec::<&str>::new(), hints, -1i32);
        let _ = conn.call_method(Some(to), "/org/freedesktop/Notifications", Some(to), "Notify", &args).await;
    });
}

/// Where a finished picture of this size lies to be drawn on: in the middle of the screen
fn middle(screen: Frame, w: u32, h: u32) -> Frame {
    Frame { x: screen.x + (screen.w - w as i32) / 2, y: screen.y + (screen.h - h as i32) / 2, w: w as i32, h: h as i32 }
}

/// Lay a picture over another one
fn lay(over: &thumbs::Image, at: Frame, on: &mut thumbs::Image) {
    for y in 0..over.h as i32 {
        for x in 0..over.w as i32 {
            let (tx, ty) = (at.x + x, at.y + y);
            if tx < 0 || ty < 0 || tx >= on.w as i32 || ty >= on.h as i32 {
                continue;
            }
            let (s, d) = (((y as u32 * over.w + x as u32) * 4) as usize, ((ty as u32 * on.w + tx as u32) * 4) as usize);
            let a = over.px[s + 3] as u32;
            for c in 0..3 {
                on.px[d + c] = ((over.px[s + c] as u32 * a + on.px[d + c] as u32 * (255 - a)) / 255) as u8;
            }
            on.px[d + 3] = 255;
        }
    }
}

/// `wl-copy` returns once it holds the picture: a failure is one the caller can name
fn copy_png_to_clipboard(path: &Path) -> Result<()> {
    let file = std::fs::File::open(path)?;
    let status = std::process::Command::new("wl-copy").args(["--type", "image/png"]).stdin(file).status().context("wl-copy")?;
    if !status.success() {
        bail!("wl-copy: {status}");
    }
    Ok(())
}

/// The shot could not be kept: say why and where the picture still lies
fn notify_lost(conn: &zbus::Connection, title: &str, why: &str, temp: &Path) {
    eprintln!("kvarts-wmd: screenshot not kept: {why}");
    let at = temp.display();
    let body = fill(&tr("{reason}. The picture is kept at {path}"), &[("reason", &why), ("path", &at)]);
    notify(conn, "dialog-error", title, &body);
}

/// Hand the shot to the editor; false = there is none to take it
async fn send_shot_edit(shot: Shot) -> bool {
    let sock = kvarts_ipc::runtime_dir().join("shell.sock");
    let Ok(stream) = UnixStream::connect(&sock).await else { return false };
    let (read, mut write) = stream.into_split();
    // kvarts-ipc writes the initial snapshot before spawning the command reader:
    // read that line first so closing the socket never races with `wr.write_all`!
    let mut lines = BufReader::new(read).lines();
    let _ = tokio::time::timeout(std::time::Duration::from_millis(500), lines.next_line()).await;
    let cmd = ShellCommand::ShotEdit(shot);
    let Ok(mut line) = serde_json::to_string(&cmd) else { return false };
    line.push('\n');
    if write.write_all(line.as_bytes()).await.is_err() || write.flush().await.is_err() {
        return false;
    }
    let answer = async {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Ok(ShellEvent::ShotTaken { ok }) = serde_json::from_str(&line) {
                return ok;
            }
        }
        false
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), answer).await.unwrap_or(false)
}

struct CaptureApi {
    conn: zbus::Connection,
    shot_open: Arc<AtomicBool>,
    sh: Arc<Shared>,
}

impl CaptureApi {
    /// Show a picture of the whole workspace in the editor
    async fn edit(&self, img: thumbs::Image, mode: String, windows: Vec<Frame>) -> String {
        let dir = shots_dir();
        let slug = timestamp_slug();
        let path = dir.join(format!("freeze-{slug}.png"));
        let blur_path = dir.join(format!("freeze-{slug}-blur.png"));
        let p = path.clone();
        let bp = blur_path.clone();
        let d = dir.clone();
        if let Err(e) = tokio::task::spawn_blocking(move || -> Result<()> {
            let mosaic = make_mosaic(&img, 12);
            thumbs::save_full_owned(&d, &p, img)?;
            thumbs::save_full_owned(&d, &bp, mosaic)?;
            unsafe { libc::malloc_trim(0) };
            Ok(())
        })
        .await
        .unwrap_or_else(|e| Err(e.into()))
        {
            self.shot_open.store(false, Ordering::SeqCst);
            eprintln!("kvarts-wmd: screenshot stage failed: {e:#}");
            return String::new();
        }
        if send_shot_edit(Shot { path: path.display().to_string(), mode: mode.clone(), windows }).await {
            return path.display().to_string();
        }
        self.shot_open.store(false, Ordering::SeqCst);
        // no editor: the shot is saved as it is; a picture made earlier already is
        if mode == "picture" { String::new() } else { self.finish_shot(path.display().to_string(), true).await }
    }
}

#[zbus::interface(name = "org.kvarts.Capture")]
impl CaptureApi {
    async fn close_shot(&self) {
        self.shot_open.store(false, Ordering::SeqCst);
    }

    async fn screenshot(&self, mode: String) -> String {
        if self.shot_open.swap(true, Ordering::SeqCst) {
            return String::new();
        }
        if mode == "workspace" {
            let img = match kwin_shot(&self.conn, "CaptureWorkspace", ShotTarget::Workspace).await {
                Ok(i) => i,
                Err(e) => {
                    self.shot_open.store(false, Ordering::SeqCst);
                    eprintln!("kvarts-wmd: screenshot failed: {e:#}");
                    notify(&self.conn, "dialog-error", &tr("Screenshot failed"), &format!("{e:#}"));
                    return String::new();
                }
            };
            let dir = screenshots_dir();
            let path = dir.join(format!("kvarts-{}.png", timestamp_slug()));
            let p = path.clone();
            if let Err(e) = tokio::task::spawn_blocking(move || {
                let r = thumbs::save_full_owned(&dir, &p, img);
                unsafe { libc::malloc_trim(0) };
                r
            })
            .await
            .unwrap_or_else(|e| Err(e.into())) {
                self.shot_open.store(false, Ordering::SeqCst);
                eprintln!("kvarts-wmd: screenshot save failed: {e:#}");
                return String::new();
            }
            if let Err(e) = copy_png_to_clipboard(&path) {
                eprintln!("kvarts-wmd: screenshot not copied: {e:#}");
            }
            let s = path.display().to_string();
            notify_shot(&self.conn, "screenshot", &path);
            self.shot_open.store(false, Ordering::SeqCst);
            return s;
        }

        // Clean up old temp shots (>10 min) so tmpfs stays tiny
        let dir = shots_dir();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let now = SystemTime::now();
            for e in rd.flatten() {
                if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                    if now.duration_since(m).unwrap_or_default().as_secs() > 600 {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }

        // Freeze the whole workspace at logical 1:1 coordinates and open the in-place overlay directly.
        // the windows are asked for at the same moment, so that their places match the picture
        let (img, windows) = tokio::join!(
            kwin_shot_opts(&self.conn, "CaptureWorkspace", ShotTarget::Workspace, false),
            sight::ask(&self.sh),
        );
        let img = match img {
            Ok(i) => i,
            Err(e) => {
                self.shot_open.store(false, Ordering::SeqCst);
                eprintln!("kvarts-wmd: screenshot freeze failed: {e:#}");
                notify(&self.conn, "dialog-error", &tr("Screenshot failed"), &format!("{e:#}"));
                return String::new();
            }
        };
        self.edit(img, mode, windows).await
    }

    /// Open a finished picture in the editor: it lies in the middle of the screen, and it is what is selected
    async fn edit_file(&self, path: String) -> String {
        if self.shot_open.swap(true, Ordering::SeqCst) {
            return String::new();
        }
        let p = PathBuf::from(&path);
        let (pic, all, outs) = tokio::join!(
            async { tokio::task::spawn_blocking(move || decode_png(&p)).await.ok().flatten() },
            kwin_shot_opts(&self.conn, "CaptureWorkspace", ShotTarget::Workspace, false),
            crate::outputs::read(),
        );
        let pointer = self.sh.state.lock().unwrap().pointer.clone();
        let screen = outs.iter().find(|o| o.enabled && o.name == pointer).or_else(|| outs.iter().find(|o| o.enabled)).and_then(crate::outputs::frame);
        let (Some(pic), Ok(mut all)) = (pic, all) else {
            self.shot_open.store(false, Ordering::SeqCst);
            notify(&self.conn, "dialog-error", &tr("The picture did not open"), &tr("The file was deleted or moved, or it is not a PNG"));
            return String::new();
        };
        let screen = screen.unwrap_or(Frame { x: 0, y: 0, w: all.w as i32, h: all.h as i32 });
        let pic = thumbs::shrink_to(&pic, (screen.w.max(1) as u32, screen.h.max(1) as u32));
        let at = middle(screen, pic.w, pic.h);
        lay(&pic, at, &mut all);
        self.edit(all, "picture".into(), vec![at]).await
    }

    /// Keep a shot that was only copied
    async fn save_shot(&self, path: String) -> String {
        // `finish_shot` moves the file, so only a temporary one of ours will do
        if Path::new(&path).parent() != Some(shots_dir().as_path()) { return String::new() }
        self.finish_shot(path, true).await
    }

    async fn finish_shot(&self, temp_path: String, save_to_pictures: bool) -> String {
        let src = PathBuf::from(&temp_path);
        if !src.is_file() {
            return String::new();
        }
        if save_to_pictures {
            let dir = screenshots_dir();
            let dst = dir.join(format!("kvarts-{}.png", timestamp_slug()));
            if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&src, &dst)) {
                notify_lost(&self.conn, &tr("Screenshot not saved"), &format!("{}: {e}", dir.display()), &src);
                return String::new();
            }
            let _ = std::fs::remove_file(&src);
            if let Err(e) = copy_png_to_clipboard(&dst) {
                eprintln!("kvarts-wmd: screenshot not copied: {e:#}");
            }
            let s = dst.display().to_string();
            notify_shot(&self.conn, "screenshot", &dst);
            s
        } else {
            if let Err(e) = copy_png_to_clipboard(&src) {
                notify_lost(&self.conn, &tr("Screenshot not copied"), &format!("{e:#}"), &src);
                return String::new();
            }
            notify_shot(&self.conn, "screenshot-copy", &src);
            temp_path
        }
    }

    /// The page that makes the browser search by this PNG (`search.rs`), "" when there is none.
    /// A picture from the folder of the shots is a temporary one and is removed.
    async fn search_page(&self, path: String) -> String {
        let made = tokio::task::spawn_blocking(move || {
            let src = Path::new(&path);
            let img = decode_png(src).context("cannot read the picture");
            if src.parent() == Some(shots_dir().as_path()) {
                let _ = std::fs::remove_file(src);
            }
            search::write_page(&shots_dir(), &img?)
        })
        .await;
        match made {
            Ok(Ok(page)) => {
                let p = page.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(search::PAGE_LIFE).await;
                    let _ = tokio::fs::remove_file(p).await;
                });
                page.display().to_string()
            }
            e => {
                eprintln!("kvarts-wmd: search by picture: {e:?}");
                notify(&self.conn, "dialog-error-symbolic", &tr("Search by picture"), &tr("Could not prepare the picture"));
                String::new()
            }
        }
    }

    async fn scan_qr(&self, path: String, x: i32, y: i32, w: i32, h: i32) -> String {
        if path.is_empty() || path.contains("..") || w <= 0 || h <= 0 {
            return "[]".into();
        }
        tokio::task::spawn_blocking(move || scan_qr_sync(Path::new(&path), x, y, w, h))
            .await
            .unwrap_or_else(|_| "[]".into())
    }

    async fn ocr(&self, path: String, x: i32, y: i32, w: i32, h: i32, engine: String) -> String {
        if path.is_empty() || path.contains("..") || w <= 0 || h <= 0 {
            return r#"{"text":"","blocks":[],"error":"invalid region"}"#.into();
        }
        tokio::task::spawn_blocking(move || ocr_sync(Path::new(&path), x, y, w, h, &engine))
            .await
            .unwrap_or_else(|_| r#"{"text":"","blocks":[],"error":"ocr task failed"}"#.into())
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct OcrBlock {
    text: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    #[serde(default)]
    line: i32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct OcrResult {
    text: String,
    blocks: Vec<OcrBlock>,
    #[serde(default)]
    error: String,
}

/// Prepare a cropped region for Tesseract: invert dark backgrounds and 2x upscale small UI crops.
fn prep_for_tesseract(img: &thumbs::Image) -> (thumbs::Image, u32) {
    let mut lum_sum: u64 = 0;
    let total = (img.w as u64 * img.h as u64).max(1);
    for p in img.px.chunks_exact(4) {
        lum_sum += (p[0] as u64 * 299 + p[1] as u64 * 587 + p[2] as u64 * 114) / 1000;
    }
    let invert = (lum_sum / total) < 128;
    let scale: u32 = if img.w <= 1200 && img.h <= 800 { 2 } else { 1 };
    let nw = img.w * scale;
    let nh = img.h * scale;
    let mut px = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let sy = y / scale;
        for x in 0..nw {
            let sx = x / scale;
            let si = ((sy * img.w + sx) * 4) as usize;
            let di = ((y * nw + x) * 4) as usize;
            if invert {
                px[di] = 255 - img.px[si];
                px[di + 1] = 255 - img.px[si + 1];
                px[di + 2] = 255 - img.px[si + 2];
            } else {
                px[di] = img.px[si];
                px[di + 1] = img.px[si + 1];
                px[di + 2] = img.px[si + 2];
            }
            px[di + 3] = 255;
        }
    }
    (thumbs::Image { w: nw, h: nh, px }, scale)
}

fn tesseract_langs() -> String {
    let has = |l: &str| Path::new("/usr/share/tessdata").join(format!("{l}.traineddata")).exists();
    match (has("rus"), has("eng")) {
        (true, true) => "rus+eng".into(),
        (true, false) => "rus".into(),
        _ => "eng".into(),
    }
}

/// Parse Tesseract `--psm 6 tsv` into clean word-level bounding boxes (filtering low-confidence noise
/// so distant columns never merge into giant stretched boxes), scaling coords back by `scale`.
fn parse_tesseract_tsv(tsv: &str, scale: u32) -> OcrResult {
    let s = scale.max(1) as i32;
    let mut blocks: Vec<OcrBlock> = Vec::new();
    let mut line_keys: Vec<(i32, i32, i32)> = Vec::new();
    for row in tsv.lines().skip(1) {
        let cols: Vec<&str> = row.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let level: i32 = cols[0].parse().unwrap_or(0);
        if level != 5 {
            continue;
        }
        let conf: f32 = cols[10].parse().unwrap_or(-1.0);
        let word = cols[11].trim();
        if word.is_empty() || conf < 25.0 {
            continue;
        }
        let key = (
            cols[2].parse().unwrap_or(0),
            cols[3].parse().unwrap_or(0),
            cols[4].parse().unwrap_or(0),
        );
        let line_idx = match line_keys.iter().position(|k| *k == key) {
            Some(i) => i as i32,
            None => {
                line_keys.push(key);
                (line_keys.len() - 1) as i32
            }
        };
        let left: i32 = cols[6].parse().unwrap_or(0) / s;
        let top: i32 = cols[7].parse().unwrap_or(0) / s;
        let width: i32 = (cols[8].parse::<i32>().unwrap_or(0) + s - 1) / s;
        let height: i32 = (cols[9].parse::<i32>().unwrap_or(0) + s - 1) / s;
        if width <= 0 || height <= 0 {
            continue;
        }
        blocks.push(OcrBlock {
            text: word.to_string(),
            x: left,
            y: top,
            w: width.max(6),
            h: height.max(8),
            line: line_idx,
        });
    }

    let mut text = String::new();
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            if blocks[i - 1].line == b.line {
                text.push(' ');
            } else {
                text.push('\n');
            }
        }
        text.push_str(&b.text);
    }
    OcrResult { text, blocks, error: String::new() }
}

fn decode_png(path: &Path) -> Option<thumbs::Image> {
    let file = std::fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let px = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        _ => return None,
    };
    Some(thumbs::Image { w: info.width, h: info.height, px })
}

fn decode_png_crop(path: &Path, x: i32, y: i32, w: i32, h: i32) -> Option<thumbs::Image> {
    Some(crop_image(&decode_png(path)?, x, y, w, h))
}

fn ocr_sync(path: &Path, x: i32, y: i32, w: i32, h: i32, engine: &str) -> String {
    let Some(cropped) = decode_png_crop(path, x, y, w, h) else {
        return r#"{"text":"","blocks":[],"error":"cannot read image"}"#.into();
    };
    let dir = shots_dir();
    let seq = SERIAL.fetch_add(1, Ordering::Relaxed);
    let crop_path = dir.join(format!("ocr-{seq}.png"));

    let res = if engine == "rapidocr" {
        if thumbs::save_full(&dir, &crop_path, &cropped).is_err() {
            OcrResult { text: String::new(), blocks: vec![], error: "save failed".into() }
        } else {
            let out = std::process::Command::new("kvarts-ocr-rapid").arg(&crop_path).output();
            match out {
                Ok(o) if o.status.success() => serde_json::from_slice::<OcrResult>(&o.stdout).unwrap_or(OcrResult {
                    text: String::new(),
                    blocks: vec![],
                    error: "invalid rapidocr output".into(),
                }),
                Ok(o) => {
                    let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    OcrResult {
                        text: String::new(),
                        blocks: vec![],
                        error: if msg.is_empty() { "RapidOCR failed".into() } else { msg },
                    }
                }
                Err(_) => OcrResult {
                    text: String::new(),
                    blocks: vec![],
                    error: "kvarts-ocr-rapid not installed".into(),
                },
            }
        }
    } else {
        let (prepped, scale) = prep_for_tesseract(&cropped);
        if thumbs::save_full(&dir, &crop_path, &prepped).is_err() {
            OcrResult { text: String::new(), blocks: vec![], error: "save failed".into() }
        } else {
            let langs = tesseract_langs();
            let out = std::process::Command::new("tesseract")
                .arg(&crop_path)
                .args(["stdout", "-l", &langs, "--psm", "6", "tsv"])
                .output();
            match out {
                Ok(o) if o.status.success() => parse_tesseract_tsv(&String::from_utf8_lossy(&o.stdout), scale),
                Ok(o) => OcrResult {
                    text: String::new(),
                    blocks: vec![],
                    error: String::from_utf8_lossy(&o.stderr).trim().to_string(),
                },
                Err(e) => OcrResult { text: String::new(), blocks: vec![], error: format!("tesseract: {e}") },
            }
        }
    };

    let _ = std::fs::remove_file(&crop_path);
    serde_json::to_string(&res).unwrap_or_else(|_| r#"{"text":"","blocks":[],"error":"serialize"}"#.into())
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
struct QrHit {
    data: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn parse_zbar_xml(xml: &str) -> Vec<QrHit> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(sym_start) = rest.find("<symbol ") {
        rest = &rest[sym_start..];
        let Some(sym_end) = rest.find("</symbol>") else { break };
        let block = &rest[..sym_end];
        rest = &rest[sym_end + 9..];

        // Extract CDATA payload
        let data = if let Some(cs) = block.find("<![CDATA[") {
            let after = &block[cs + 9..];
            after.find("]]>").map(|ce| after[..ce].to_string())
        } else {
            None
        };
        let Some(data) = data.filter(|s| !s.is_empty()) else { continue };

        // Extract polygon points='x1,y1 x2,y2 ...'
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        if let Some(ps) = block.find("points='").or_else(|| block.find("points=\"")) {
            let quote = block.as_bytes()[ps + 7] as char;
            let after = &block[ps + 8..];
            if let Some(pe) = after.find(quote) {
                for pair in after[..pe].split_whitespace() {
                    if let Some((xs, ys)) = pair.split_once(',') {
                        if let (Ok(px), Ok(py)) = (xs.parse::<i32>(), ys.parse::<i32>()) {
                            min_x = min_x.min(px);
                            min_y = min_y.min(py);
                            max_x = max_x.max(px);
                            max_y = max_y.max(py);
                        }
                    }
                }
            }
        }
        if min_x <= max_x && min_y <= max_y {
            out.push(QrHit { data, x: min_x, y: min_y, w: (max_x - min_x).max(16), h: (max_y - min_y).max(16) });
        }
    }
    out
}

fn scan_qr_sync(path: &Path, x: i32, y: i32, w: i32, h: i32) -> String {
    let Some(cropped) = decode_png_crop(path, x, y, w, h) else { return "[]".into() };
    let dir = shots_dir();
    let seq = SERIAL.fetch_add(1, Ordering::Relaxed);
    let crop_path = dir.join(format!("qr-{seq}.png"));
    if thumbs::save_full(&dir, &crop_path, &cropped).is_err() {
        return "[]".into();
    }
    let output = std::process::Command::new("zbarimg")
        .args(["--quiet", "--xml", "-Sdisable", "-Sqrcode.enable"])
        .arg(&crop_path)
        .output();
    let _ = std::fs::remove_file(&crop_path);
    let Ok(o) = output else { return "[]".into() };
    let xml = String::from_utf8_lossy(&o.stdout);
    let hits = parse_zbar_xml(&xml);
    serde_json::to_string(&hits).unwrap_or_else(|_| "[]".into())
}

pub fn spawn(sh: Arc<Shared>) {
    tokio::spawn(async move {
        let Ok(conn) = zbus::Connection::session().await else {
            eprintln!("kvarts-wmd: screen portal: no session D-Bus");
            return;
        };
        let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
        if let Err(e) = conn.object_server().at(OBJECT_PATH, ScreenshotPortal { conn: conn.clone() }).await {
            eprintln!("kvarts-wmd: screenshot portal object: {e}");
            return;
        }
        if let Err(e) = conn.object_server().at(OBJECT_PATH, ScreenCastPortal { conn: conn.clone(), sessions }).await {
            eprintln!("kvarts-wmd: screencast portal object: {e}");
            return;
        }
        let shot_open = Arc::new(AtomicBool::new(false));
        if let Err(e) = conn.object_server().at(CAPTURE_PATH, CaptureApi { conn: conn.clone(), shot_open, sh }).await {
            eprintln!("kvarts-wmd: capture object: {e}");
            return;
        }
        if let Err(e) = conn.request_name(BUS_NAME).await {
            eprintln!("kvarts-wmd: screen portal name {BUS_NAME}: {e}");
            return;
        }
        eprintln!("kvarts-wmd: serving {BUS_NAME}");
        std::future::pending::<()>().await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_source_types() {
        assert_eq!(screencast_modes(1), vec![ScreenPickMode::Output]);
        assert_eq!(screencast_modes(2), vec![ScreenPickMode::Window]);
        assert_eq!(screencast_modes(3), vec![ScreenPickMode::Output, ScreenPickMode::Window]);
        assert_eq!(screencast_modes(0), vec![ScreenPickMode::Output, ScreenPickMode::Window]);
    }

    #[test]
    fn pictures_of_any_depth_are_read() {
        let f = std::env::temp_dir().join(format!("kvarts-wmd-depth-{}.png", std::process::id()));
        for (color, depth, data) in [
            (png::ColorType::Grayscale, png::BitDepth::Eight, vec![0x40]),
            (png::ColorType::Rgb, png::BitDepth::Sixteen, vec![0x40, 0, 0x40, 0, 0x40, 0]),
        ] {
            let mut e = png::Encoder::new(std::fs::File::create(&f).unwrap(), 1, 1);
            e.set_color(color);
            e.set_depth(depth);
            e.write_header().unwrap().write_image_data(&data).unwrap();
            assert_eq!(decode_png(&f).unwrap().px, [0x40, 0x40, 0x40, 0xff]);
        }
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn a_picture_lies_in_the_middle_of_its_screen() {
        let at = middle(Frame { x: 4, y: 0, w: 4, h: 3 }, 2, 1);
        assert_eq!(at, Frame { x: 5, y: 1, w: 2, h: 1 });
        let mut all = thumbs::Image { w: 8, h: 3, px: vec![9; 8 * 3 * 4] };
        let pic = thumbs::Image { w: 2, h: 1, px: vec![200, 0, 0, 255, 0, 0, 0, 0] };
        lay(&pic, at, &mut all);
        let px = |x: usize, y: usize| all.px[(y * 8 + x) * 4..][..4].to_vec();
        assert_eq!(px(5, 1), [200, 0, 0, 255]);
        assert_eq!(px(6, 1), [9, 9, 9, 255], "what is see-through shows the screen");
        assert_eq!(px(4, 1), [9; 4]);
        // one that sticks out does not break anything
        lay(&pic, Frame { x: 7, y: -1, w: 2, h: 1 }, &mut all);
    }

    #[test]
    fn parses_zbar_xml_qr_hits() {
        let xml = "<barcodes><source><index><symbol type='QR-Code' quality='1'><polygon points='10,20 110,20 110,120 10,120'/><data><![CDATA[https://example.com]]></data></symbol></index></source></barcodes>";
        let hits = parse_zbar_xml(xml);
        assert_eq!(hits, vec![QrHit { data: "https://example.com".into(), x: 10, y: 20, w: 100, h: 100 }]);
    }

    #[test]
    fn parses_tesseract_tsv_lines_and_scales_coords() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
5\t1\t1\t1\t1\t1\t20\t40\t60\t20\t95\tHello\n\
5\t1\t1\t1\t1\t2\t90\t40\t70\t20\t95\tworld\n\
5\t1\t1\t1\t2\t1\t20\t80\t100\t20\t90\tПривет\n\
5\t1\t1\t1\t3\t1\t20\t120\t40\t20\t10\tnoise\n";
        let res = parse_tesseract_tsv(tsv, 2);
        assert_eq!(res.text, "Hello world\nПривет");
        assert_eq!(res.blocks.len(), 3);
        assert_eq!(res.blocks[0], OcrBlock { text: "Hello".into(), x: 10, y: 20, w: 30, h: 10, line: 0 });
        assert_eq!(res.blocks[1], OcrBlock { text: "world".into(), x: 45, y: 20, w: 35, h: 10, line: 0 });
        assert_eq!(res.blocks[2], OcrBlock { text: "Привет".into(), x: 10, y: 40, w: 50, h: 10, line: 1 });
    }
}
