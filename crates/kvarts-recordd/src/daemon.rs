//! The state and its rules. Everything arrives as a `Msg`; `look` brings the replay in line with what is wanted.
use crate::{
    engine::{self, End, Run, What},
    files,
    settings::{Mode, Settings},
    watch::{self, Screens},
    Msg,
};
use anyhow::Result;
use kvarts_config::i18n::{tr_noop, Catalog};
use kvarts_proto::{CastTarget, ConfigCommand, EngineCommand, EngineEvent, RecordCommand, RecordEvent, RecordState, ReplayState, ScreenPickMode, ScreenPickResult};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::AsyncWriteExt,
    sync::{broadcast, mpsc},
};

/// a closed game keeps its buffer this long: the best moment may be the last one
const AFTER_GAME: Duration = Duration::from_secs(30);

struct Replay {
    run: Run,
    monitor: String,
    with: Settings,
    size: (u32, u32),
    started: bool,
}

struct Recording {
    run: Run,
    path: PathBuf,
    mic: bool,
    what: Option<ScreenPickResult>,
    started: bool,
}

/// a recording whose file is being finished
struct Clip {
    path: PathBuf,
    started: bool,
}

struct Daemon {
    to: mpsc::UnboundedSender<Msg>,
    events: broadcast::Sender<RecordEvent>,
    /// what clients see
    shown: Arc<Mutex<RecordState>>,
    follow: tokio::sync::watch::Sender<bool>,
    /// `None` until the settings are here: nothing is recorded on a guess
    settings: Option<Settings>,
    lang: Option<String>,
    /// switched by hand; the setting takes over again when it is changed
    by_hand: Option<bool>,
    screens: Screens,
    /// `None` until the lock screen answered: a locked session must not be recorded
    locked: Option<bool>,
    game: Game,
    replay: Option<Replay>,
    recording: Option<Recording>,
    /// runs told to stop that have not ended yet
    ending: HashMap<u64, Option<Clip>>,
    size: (u32, u32),
    next: u64,
    /// failures in a row and when to try again
    failures: u32,
    retry: Option<Instant>,
    st: RecordState,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Is a game open? One that closed counts for `AFTER_GAME` more; without a game before it nothing does, or a changed
/// setting would keep recording the desktop.
enum Game {
    None,
    Open,
    Gone(Instant),
}

impl Game {
    /// the answer, and when to look again
    fn look(&mut self, open: bool, now: Instant) -> (bool, Option<Duration>) {
        let mut again = None;
        *self = match *self {
            _ if open => Game::Open,
            Game::Open => {
                again = Some(AFTER_GAME);
                Game::Gone(now)
            }
            Game::Gone(t) if now.duration_since(t) < AFTER_GAME => Game::Gone(t),
            _ => Game::None,
        };
        (!matches!(self, Game::None), again)
    }
}

/// what the replay should be doing, before the monitor is known
fn wanted(mode: Mode, by_hand: Option<bool>, locked: Option<bool>, game: bool) -> ReplayState {
    if !by_hand.unwrap_or(mode != Mode::Off) {
        ReplayState::Off
    } else if locked != Some(false) {
        ReplayState::Locked
    } else if mode == Mode::Games && !game {
        ReplayState::Waiting
    } else {
        ReplayState::On
    }
}

/// 2 s, 4 s, ... a minute
fn pause(failures: u32) -> Duration {
    Duration::from_secs((1u64 << failures.min(6)).min(60))
}

impl Daemon {
    fn publish(&mut self) {
        let mut shown = self.shown.lock().unwrap();
        if *shown != self.st {
            *shown = self.st.clone();
            let _ = self.events.send(RecordEvent::State { state: self.st.clone() });
        }
    }

    /// The catalog is read for one message and dropped: it would be the largest thing in this process.
    fn say(&self, id: &str) -> String {
        let lang = kvarts_config::i18n::ui_lang(self.lang.as_deref());
        Catalog::load(&lang, &kvarts_config::i18n::dirs()).tr(id)
    }

    /// `file` is what the notification is about: its frame is shown, a click leads to it
    fn notify(&self, icon: &'static str, title: String, body: String, file: Option<&Path>) {
        use zbus::zvariant::Value;
        let mut hints: HashMap<&str, Value> = HashMap::new();
        if let Some(f) = file {
            hints.insert("x-kde-urls", vec![kvarts_proto::uri::of(f)].into());
            hints.insert("x-kvarts-kind", "recording".into());
        }
        tokio::spawn(async move {
            let Ok(bus) = zbus::Connection::session().await else { return };
            let args = ("Kvarts", 0u32, icon, title, body, Vec::<&str>::new(), hints, -1i32);
            let to = "org.freedesktop.Notifications";
            if let Err(e) = bus.call_method(Some(to), "/org/freedesktop/Notifications", Some(to), "Notify", &args).await {
                eprintln!("kvarts-recordd: notification: {e}");
            }
        });
    }

    fn fail(&mut self, title: &str, why: &str) {
        eprintln!("kvarts-recordd: {title}: {why}");
        let title = self.say(title);
        self.st.error = if why.is_empty() { title.clone() } else { format!("{title}: {why}") };
        self.notify("dialog-error", title, why.to_string(), None);
    }

    fn saved(&mut self, title: &str, path: &Path) {
        self.st.last = path.to_string_lossy().into();
        self.st.error.clear();
        if self.settings.as_ref().is_some_and(|s| s.notify) {
            self.notify("video-x-generic", self.say(title), path.file_name().unwrap_or_default().to_string_lossy().into(), Some(path));
        }
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn later(&self, d: Duration) {
        let to = self.to.clone();
        tokio::spawn(async move {
            tokio::time::sleep(d).await;
            let _ = to.send(Msg::Look);
        });
    }

    fn stop_replay(&mut self) {
        if let Some(r) = self.replay.take() {
            self.ending.insert(r.run.id, None);
        }
        self.st.saving = false;
        self.st.replay_since = 0;
        (self.st.filled_secs, self.st.filled_mb) = (0, 0);
    }

    fn stop_recording(&mut self) {
        if let Some(r) = self.recording.take() {
            // the file is still being finished: it is announced when the engine has ended
            self.ending.insert(r.run.id, Some(Clip { path: r.path, started: r.started }));
        }
        self.forget_recording();
    }

    fn forget_recording(&mut self) {
        self.st.recording = false;
        (self.st.recording_since, self.st.paused_at) = (0, 0);
        (self.st.recording_mic, self.st.muted, self.st.recording_what) = (false, false, None);
    }

    /// Bring the replay in line with the settings, the windows and the lock.
    fn look(&mut self) {
        let Some(s) = self.settings.clone() else { return };
        self.follow.send_if_modified(|f| {
            let need = self.by_hand.unwrap_or(s.mode != Mode::Off);
            std::mem::replace(f, need) != need
        });
        // a game that just closed counts for a little longer
        let game = self.game.look(self.screens.game(), Instant::now());
        if let Some(rest) = game.1 {
            self.later(rest);
        }
        let game = game.0;
        let want = wanted(s.mode, self.by_hand, self.locked, game);
        // the clip being written is finished first; a lock wipes the buffer right after it
        if self.st.saving {
            return;
        }
        if want != ReplayState::On {
            if self.replay.is_some() {
                self.stop_replay();
            }
            self.st.replay = want;
            self.failures = 0;
            self.retry = None;
        } else {
            let monitor = if s.screen.is_empty() { self.screens.monitor(self.replay.as_ref().map(|r| r.monitor.as_str())) } else { Some(s.screen.clone()) };
            let keep = self.replay.as_ref().is_some_and(|r| Some(&r.monitor) == monitor.as_ref() && r.with.picture() == s.picture());
            if keep {
                let r = self.replay.as_mut().unwrap();
                if (r.with.secs, r.with.max_mb) != (s.secs, s.max_mb) {
                    r.run.send(EngineCommand::Limit { secs: s.secs, max_mb: s.buffer_mb(r.size.0, r.size.1) });
                }
                r.with = s.clone();
            } else {
                self.stop_replay();
                self.st.replay = ReplayState::Starting;
                match monitor {
                    Some(m) if self.retry.is_none_or(|t| t <= Instant::now()) => self.start_replay(m, &s),
                    // no monitor yet: the windows are still to come
                    _ => {}
                }
            }
        }
        self.st.replay_secs = s.secs;
        self.st.replay_max_mb = s.buffer_mb(self.size.0, self.size.1);
        self.show_running();
    }

    fn start_replay(&mut self, monitor: String, s: &Settings) {
        self.retry = None;
        let folder = if s.disk {
            match files::ready_folder(s) {
                Ok(f) => Some(f),
                Err(e) => return self.replay_failed(&e.to_string()),
            }
        } else {
            None
        };
        let id = self.id();
        let run = engine::start(id, CastTarget::Output { name: monitor.clone() }, What::Replay { folder }, s.clone(), self.to.clone());
        self.replay = Some(Replay { run, monitor, with: s.clone(), size: self.size, started: false });
    }

    /// try again later, tell about it once
    fn replay_failed(&mut self, why: &str) {
        self.failures += 1;
        if self.failures == 1 {
            self.fail(tr_noop("Instant replay does not work"), why);
        }
        self.st.replay = ReplayState::Starting;
        let d = pause(self.failures);
        self.retry = Some(Instant::now() + d);
        self.later(d);
    }

    fn show_running(&mut self) {
        self.st.mic_live = self.replay.as_ref().is_some_and(|r| r.started && r.with.mic) || self.recording.as_ref().is_some_and(|r| r.started && r.mic && !self.st.muted);
        if self.replay.is_none() && self.recording.is_none() {
            self.st.encoder.clear();
        }
    }

    async fn command(&mut self, c: RecordCommand) {
        let Some(s) = self.settings.clone() else { return };
        match c {
            RecordCommand::Replay { on } => {
                let is = self.by_hand.unwrap_or(s.mode != Mode::Off);
                self.by_hand = Some(on.unwrap_or(!is));
                self.look();
            }
            RecordCommand::Save { secs } => {
                if self.st.saving {
                    return;
                }
                if !self.replay.as_ref().is_some_and(|r| r.started) {
                    return self.fail(tr_noop("There is nothing to save: instant replay is not running"), "");
                }
                match files::ready_folder(&s) {
                    Ok(dir) => {
                        self.st.saving = true;
                        let path = files::name(&dir, true).to_string_lossy().into();
                        self.replay.as_ref().unwrap().run.send(EngineCommand::Save { path, secs: secs.unwrap_or(s.secs) });
                    }
                    Err(e) => self.fail(tr_noop("The replay was not saved"), &e.to_string()),
                }
            }
            RecordCommand::Record { .. } if self.recording.is_some() => self.stop_recording(),
            RecordCommand::Record { target } => self.record(&target, &s).await,
            RecordCommand::Stop => self.stop_recording(),
            RecordCommand::Pause { on } => {
                let Some(r) = self.recording.as_ref().filter(|r| r.started) else { return };
                let paused = self.st.paused_at != 0;
                if on.unwrap_or(!paused) != paused {
                    r.run.send(EngineCommand::Pause { on: !paused });
                    if paused {
                        self.st.recording_since += now().saturating_sub(self.st.paused_at);
                        self.st.paused_at = 0;
                    } else {
                        self.st.paused_at = now();
                    }
                }
            }
            RecordCommand::Mute { on } => {
                let Some(r) = self.recording.as_ref().filter(|r| r.started && r.mic) else { return };
                self.st.muted = on.unwrap_or(!self.st.muted);
                r.run.send(EngineCommand::Mute { on: self.st.muted });
                self.show_running();
            }
            RecordCommand::Mic { on } => {
                let set = ConfigCommand::Set { key: "record.audio_mic".into(), value: on.unwrap_or(!s.mic).into(), screen: None };
                let sent: Result<()> = async {
                    let mut c = tokio::net::UnixStream::connect(kvarts_ipc::runtime_dir().join("config.sock")).await?;
                    c.write_all(format!("{}\n", serde_json::to_string(&set)?).as_bytes()).await?;
                    c.shutdown().await?;
                    Ok(())
                }
                .await;
                if let Err(e) = sent {
                    self.fail(tr_noop("The microphone was not switched"), &e.to_string());
                }
            }
            RecordCommand::Measure => {
                if let Some(r) = self.replay.as_ref().filter(|r| r.started) {
                    r.run.send(EngineCommand::Measure);
                }
            }
            RecordCommand::Reveal => {
                let last = PathBuf::from(&self.st.last);
                let (method, path) = if last.is_file() { ("ShowItems", last) } else { ("ShowFolders", files::folder(&s)) };
                let uri = kvarts_proto::uri::of(&path);
                tokio::spawn(async move {
                    let Ok(bus) = zbus::Connection::session().await else { return };
                    let to = "org.freedesktop.FileManager1";
                    if let Err(e) = bus.call_method(Some(to), "/org/freedesktop/FileManager1", Some(to), method, &(vec![uri], "")).await {
                        eprintln!("kvarts-recordd: file manager: {e}");
                    }
                });
            }
        }
    }

    async fn record(&mut self, target: &str, s: &Settings) {
        let ask = |m: &[ScreenPickMode]| CastTarget::Ask { modes: m.to_vec() };
        let target = match target {
            "region" => ask(&[ScreenPickMode::Region]),
            "window" => ask(&[ScreenPickMode::Window]),
            "screen" => {
                let here = if s.screen.is_empty() { watch::screens_now().await.and_then(|w| w.monitor(None)) } else { Some(s.screen.clone()) };
                here.map(|name| CastTarget::Output { name }).unwrap_or_else(|| ask(&[ScreenPickMode::Output]))
            }
            _ => ask(&[ScreenPickMode::Region, ScreenPickMode::Window, ScreenPickMode::Output]),
        };
        match files::ready_folder(s) {
            Ok(dir) => {
                let (id, path) = (self.id(), files::name(&dir, false));
                self.st.error.clear();
                let run = engine::start(id, target, What::File(path.clone()), s.clone(), self.to.clone());
                self.recording = Some(Recording { run, path, mic: s.mic, what: None, started: false });
            }
            Err(e) => self.fail(tr_noop("The recording did not start"), &e.to_string()),
        }
    }

    fn engine(&mut self, id: u64, e: EngineEvent) {
        let replay = self.replay.as_ref().is_some_and(|r| r.run.id == id);
        match e {
            EngineEvent::Started { encoder } => {
                if replay {
                    self.replay.as_mut().unwrap().started = true;
                    self.st.replay = ReplayState::On;
                    self.st.replay_since = now();
                    self.failures = 0;
                    self.st.error.clear();
                } else if let Some(r) = self.recording.as_mut().filter(|r| r.run.id == id) {
                    r.started = true;
                    self.st.recording = true;
                    self.st.recording_since = now();
                    (self.st.recording_mic, self.st.recording_what) = (r.mic, r.what.clone());
                    self.watch_disk(id);
                } else if let Some(Some(r)) = self.ending.get_mut(&id) {
                    r.started = true;
                    return;
                } else {
                    return;
                }
                self.st.encoder = encoder;
                self.show_running();
            }
            EngineEvent::Saved { path, .. } if replay => {
                self.st.saving = false;
                let path = PathBuf::from(path);
                self.saved(tr_noop("Replay saved"), &path);
                if let (Some(s), Some(dir)) = (&self.settings, path.parent()) {
                    files::trim(dir, s.limit_gb, &path);
                }
                self.look();
            }
            EngineEvent::SaveFailed { error } if replay => {
                self.st.saving = false;
                self.fail(tr_noop("The replay was not saved"), &error);
                self.look();
            }
            EngineEvent::Filled { secs, mb } if replay => (self.st.filled_secs, self.st.filled_mb) = (secs, mb),
            EngineEvent::Warning { error } => self.fail(tr_noop("Part of the recording is missing"), &error),
            _ => {}
        }
    }

    /// a recording ends before the disk is full: an unfinished file cannot be played
    fn watch_disk(&mut self, id: u64) {
        let Some(r) = self.recording.as_ref().filter(|r| r.run.id == id) else { return };
        if r.path.parent().and_then(|d| files::free(d).ok()).is_some_and(|f| f < files::MIN_FREE / 2) {
            self.stop_recording();
            return self.fail(tr_noop("The recording was stopped: the disk is almost full"), "");
        }
        let to = self.to.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let _ = to.send(Msg::Disk(id));
        });
    }

    fn ended(&mut self, id: u64, end: End) {
        if self.replay.as_ref().is_some_and(|r| r.run.id == id) {
            let saving = self.st.saving;
            self.replay = None;
            self.stop_replay();
            if saving {
                self.fail(tr_noop("The replay was not saved"), "");
            }
            let why = match end {
                End::Failed(e) => e,
                // the monitor went to sleep or was unplugged: it is looked for again
                _ => {
                    self.st.replay = ReplayState::Starting;
                    self.retry = Some(Instant::now() + Duration::from_secs(3));
                    self.later(Duration::from_secs(3));
                    self.show_running();
                    return;
                }
            };
            self.replay_failed(&why);
            self.show_running();
            return;
        }
        let r = match self.recording.take_if(|r| r.run.id == id) {
            Some(r) => Some(Clip { path: r.path, started: r.started }),
            None => self.ending.remove(&id).flatten(),
        };
        let Some(r) = r else { return };
        if self.recording.is_none() {
            self.forget_recording();
        }
        match end {
            End::Cancelled => {}
            End::Failed(e) => self.fail(tr_noop("The recording failed"), &e),
            _ if r.started => self.saved(tr_noop("Recording saved"), &r.path),
            // stopped before the first picture: an empty file of this run
            _ => {
                let _ = std::fs::remove_file(&r.path);
            }
        }
        self.show_running();
    }

    async fn on(&mut self, m: Msg) {
        match m {
            Msg::Command(c) => self.command(c).await,
            Msg::Settings(s, lang) => {
                self.lang = lang;
                if self.settings.as_ref().is_some_and(|o| o.mode != s.mode) {
                    self.by_hand = None;
                }
                if self.settings.as_ref() != Some(&s) {
                    // what was set may be what was wrong
                    self.retry = None;
                    self.settings = Some(*s);
                    self.look();
                }
            }
            Msg::Screens(s) => {
                self.screens = s;
                self.look();
            }
            Msg::Locked(l) => {
                self.locked = Some(l);
                self.look();
            }
            Msg::Size(id, w, h) => {
                if let Some(r) = self.replay.as_mut().filter(|r| r.run.id == id) {
                    r.size = (w, h);
                    self.size = (w, h);
                    self.st.replay_max_mb = r.with.buffer_mb(w, h);
                }
            }
            Msg::What(id, what) => {
                if let Some(r) = self.recording.as_mut().filter(|r| r.run.id == id) {
                    r.what = what;
                }
            }
            Msg::Engine(id, e) => self.engine(id, e),
            Msg::Ended(id, end) => self.ended(id, end),
            Msg::Disk(id) => self.watch_disk(id),
            Msg::Look => self.look(),
            Msg::Quit => {}
        }
        self.publish();
    }
}

pub async fn run() -> Result<()> {
    let (to, mut inbox) = mpsc::unbounded_channel();
    let (events, _) = broadcast::channel(16);
    let (follow, needed) = tokio::sync::watch::channel(false);
    let shown = Arc::new(Mutex::new(RecordState::default()));
    {
        let (events, shown, to) = (events.clone(), shown.clone(), to.clone());
        let snapshot: kvarts_ipc::Snapshot<RecordEvent> = Arc::new(move || RecordEvent::State { state: shown.lock().unwrap().clone() });
        let on_cmd: kvarts_ipc::OnCommand<RecordCommand> = Arc::new(move |c| {
            let _ = to.send(Msg::Command(c));
        });
        let guard = kvarts_ipc::Guard { command: |_| Some("recording"), event: |e, may| may("recording").then_some(e) };
        tokio::spawn(async move {
            if let Err(e) = kvarts_ipc::serve_guarded("record", events, snapshot, on_cmd, guard).await {
                eprintln!("kvarts-recordd: record.sock: {e:#}");
                std::process::exit(1);
            }
        });
    }
    tokio::spawn(watch::settings(to.clone()));
    tokio::spawn(watch::screens(to.clone(), needed));
    tokio::spawn(watch::lock(to.clone()));
    {
        let to = to.clone();
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::spawn(async move {
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            let _ = to.send(Msg::Quit);
        });
    }
    let mut d = Daemon {
        to,
        events,
        shown,
        follow,
        settings: None,
        lang: None,
        by_hand: None,
        screens: Default::default(),
        locked: None,
        game: Game::None,
        replay: None,
        recording: None,
        ending: HashMap::new(),
        size: (0, 0),
        next: 0,
        failures: 0,
        retry: None,
        st: Default::default(),
    };
    while let Some(m) = inbox.recv().await {
        if matches!(m, Msg::Quit) {
            break;
        }
        d.on(m).await;
    }
    // finish the files before leaving
    d.settings = None;
    d.stop_replay();
    d.stop_recording();
    let end = tokio::time::Instant::now() + Duration::from_secs(25);
    while !d.ending.is_empty() {
        match tokio::time::timeout_at(end, inbox.recv()).await {
            Ok(Some(Msg::Ended(id, _))) => {
                d.ending.remove(&id);
            }
            Ok(Some(_)) => {}
            _ => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_game_counts_a_little_longer() {
        let (t, mut g) = (Instant::now(), Game::None);
        assert_eq!(g.look(false, t), (false, None));
        assert_eq!(g.look(true, t), (true, None));
        assert_eq!(g.look(false, t), (true, Some(AFTER_GAME)));
        assert_eq!(g.look(false, t + AFTER_GAME / 2), (true, None));
        assert_eq!(g.look(false, t + AFTER_GAME), (false, None));
    }

    #[test]
    fn when_the_replay_runs() {
        use ReplayState::*;
        let open = Some(false);
        assert_eq!(wanted(Mode::Off, None, open, true), Off);
        assert_eq!(wanted(Mode::Games, None, open, false), Waiting);
        assert_eq!(wanted(Mode::Games, None, open, true), On);
        assert_eq!(wanted(Mode::Always, None, open, false), On);
        assert_eq!(wanted(Mode::Off, Some(true), open, false), On);
        assert_eq!(wanted(Mode::Always, Some(false), open, true), Off);
        assert_eq!(wanted(Mode::Always, None, Some(true), true), Locked);
        // not known yet: as if locked
        assert_eq!(wanted(Mode::Always, None, None, true), Locked);
    }

    #[test]
    fn retries_slow_down() {
        assert_eq!(pause(1).as_secs(), 2);
        assert_eq!(pause(60).as_secs(), 60);
    }
}
