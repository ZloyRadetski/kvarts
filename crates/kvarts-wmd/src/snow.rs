//! Snow: turns the settings (`weather.*`) and the chosen package of the `weather` slot into `snow.json`, and keeps the
//! KWin effect `kwin/snow` loaded only while it is on. The effect is never enabled in kwinrc: switched off, there is
//! nothing of it in KWin. Off is written first and the effect unloaded a moment later, so the snow can melt.

use crate::EffectsProxy;
use kvarts_config::weather::{self, Look};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::OnceLock, time::Duration};
use tokio::{sync::watch, time::Instant};

const EFFECT: &str = "kvartssnow";
/// the effect melts its snow in about 3 s
const MELT: Duration = Duration::from_secs(4);
/// The longest wait for the next day: sleep does not count while the computer is suspended, and the clock or the time
/// zone may be changed.
const LOOK_AGAIN: Duration = Duration::from_secs(600);
/// KWin may still be starting. After this many seconds only its script (`kwin_is_back`) or a setting starts another try
const TRIES: u32 = 30;

/// (month, day)
type Day = (u32, u32);

#[derive(Debug, Clone, PartialEq, Default)]
struct Wish {
    on: bool,
    /// only from the first day to the last one, both included
    days: Option<(Day, Day)>,
    /// `snow.json` without `on` and `look`
    values: Value,
    /// manifest of the package
    package: PathBuf,
}

impl Wish {
    fn read(values: &Value) -> Wish {
        let w = &values["weather"];
        let flag = |key: &str, default: bool| w[key].as_bool().unwrap_or(default);
        let num = |key: &str, default: f64, min: f64, max: f64| w[key].as_f64().unwrap_or(default).clamp(min, max);
        // a month is a choice and so a string
        let part = |key: &str, default: u32, max: u32| {
            w[key].as_u64().or_else(|| w[key].as_f64().map(|n| n as u64)).or_else(|| w[key].as_str()?.parse().ok())
                .and_then(|n| u32::try_from(n).ok()).filter(|n| (1..=max).contains(n)).unwrap_or(default)
        };
        let days = ((part("from_month", 12, 12), part("from_day", 1, 31)), (part("to_month", 2, 12), part("to_day", 28, 31)));
        let battery = w["battery"].as_str().filter(|b| ["full", "piles", "off"].contains(b)).unwrap_or("piles");
        Wish {
            on: flag("on", false),
            days: flag("by_dates", false).then_some(days),
            values: json!({
                "falling": flag("falling", true), "piles": flag("piles", true),
                "amount": num("amount", 1.0, 0.1, 3.0), "speed": num("speed", 1.0, 0.2, 4.0), "wind": num("wind", 0.0, -1.0, 1.0),
                "size": num("size", 1.0, 0.3, 3.0), "fps": num("fps", 30.0, 15.0, 60.0).round() as u32,
                "pile_height": num("pile_height", 24.0, 4.0, 60.0), "growth": num("growth", 1.0, 0.1, 10.0),
                "battery": battery,
                "balls": flag("balls", true), "ball_size": num("ball_size", 56.0, 20.0, 100.0),
            }),
            package: values["slots"]["weather"]["file"].as_str().and_then(|u| u.strip_prefix("file://")).unwrap_or_default().into(),
        }
    }

    fn on_at(&self, today: Day) -> bool { self.on && self.days.is_none_or(|(from, to)| in_days(today, from, to)) }

    fn text(&self, on: bool, look: &Look) -> String {
        let mut v = self.values.clone();
        (v["on"], v["look"]) = (json!(on), json!(look));
        v.to_string()
    }
}

/// both ends included; a last day before the first one is in the next year. A day the month does not have (31 February)
/// is simply its end.
fn in_days(today: Day, from: Day, to: Day) -> bool {
    if from <= to { from <= today && today <= to } else { today >= from || today <= to }
}

unsafe extern "C" {
    fn tzset();
}

/// today and the time until tomorrow
fn today() -> (Day, Duration) {
    // SAFETY: both pointers are to locals; localtime_r keeps none of them. tzset: the zone may have changed.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        tzset();
        libc::localtime_r(&now, &mut tm);
        tm
    };
    let gone = tm.tm_hour * 3600 + tm.tm_min * 60 + tm.tm_sec;
    ((tm.tm_mon as u32 + 1, tm.tm_mday as u32), Duration::from_secs((86_401 - gone).max(1) as u64))
}

/// what is asked of KWin; a trait so the order of things can be tested without it
trait Kwin {
    /// `None`: KWin does not answer
    async fn loaded(&self) -> Option<bool>;
    async fn load(&self) -> bool;
    async fn reconfigure(&self);
    async fn unload(&self);
}

struct Bus(zbus::Connection);

impl Bus {
    /// KWin that hangs must not hang us
    async fn ask<T>(&self, call: impl AsyncFnOnce(&EffectsProxy<'_>) -> zbus::Result<T>) -> Option<T> {
        let go = async { call(&EffectsProxy::new(&self.0).await?).await };
        tokio::time::timeout(Duration::from_secs(5), go).await.ok()?.ok()
    }
}

impl Kwin for Bus {
    async fn loaded(&self) -> Option<bool> { self.ask(async |fx| fx.is_effect_loaded(EFFECT).await).await }
    async fn load(&self) -> bool { self.ask(async |fx| fx.load_effect(EFFECT).await).await.unwrap_or(false) }
    async fn reconfigure(&self) { self.ask(async |fx| fx.reconfigure_effect(EFFECT).await).await; }
    async fn unload(&self) { self.ask(async |fx| fx.unload_effect(EFFECT).await).await; }
}

static WISH: OnceLock<watch::Sender<Option<Wish>>> = OnceLock::new();

pub fn start(conn: zbus::Connection) {
    if kvarts_config::apply::disabled() {
        eprintln!("kvarts-wmd: KVARTS_NO_APPLY: the snow effect is left alone");
        return;
    }
    let (tx, rx) = watch::channel(None);
    if WISH.set(tx).is_ok() {
        tokio::spawn(work(Bus(conn), rx, kvarts_ipc::runtime_dir().join("snow.json"), today));
    }
}

/// the settings after every change of any of them
pub fn feed(values: &Value) {
    let Some(tx) = WISH.get() else { return };
    let new = Some(Wish::read(values));
    tx.send_if_modified(|now| {
        let changed = *now != new;
        *now = new;
        changed
    });
}

/// KWin's script has (re)started: a new KWin knows nothing of the effect
pub fn kwin_is_back() {
    if let Some(tx) = WISH.get() { tx.send_modify(|_| {}); }
}

/// the look of the package; without a usable one the effect's own dots fall
fn look_of(manifest: &Path) -> Look {
    match manifest.parent().ok_or_else(|| "no package".to_string()).and_then(weather::read) {
        Ok((look, skipped)) => {
            for s in skipped { eprintln!("kvarts-wmd: snow: picture left out: {s}"); }
            look
        }
        Err(e) => {
            eprintln!("kvarts-wmd: snow: {}: {e}", manifest.display());
            Look::default()
        }
    }
}

/// writes `snow.json` when it differs; true = it did
fn write(file: &Path, text: &str) -> bool {
    if std::fs::read_to_string(file).is_ok_and(|now| now == text) { return false }
    if let Err(e) = kvarts_config::store::write_atomic(file, text) { eprintln!("kvarts-wmd: snow.json: {e:#}"); }
    true
}

async fn work(kwin: impl Kwin, mut wish: watch::Receiver<Option<Wish>>, file: PathBuf, today: impl Fn() -> (Day, Duration)) {
    // the package is read again when a setting changed, not on every look at the clock
    let mut known: Option<(Wish, Look)> = None;
    let mut unload_at: Option<Instant> = None;
    let (mut tries, mut told, mut first) = (0, false, true);
    loop {
        let (fresh, now) = { let w = wish.borrow_and_update(); (w.has_changed(), w.clone()) };
        if fresh { tries = 0; }
        let mut again = None;
        if let Some(w) = now {
            let (day, tomorrow) = today();
            let on = w.on_at(day);
            if w.on && w.days.is_some() { again = Some(tomorrow.min(LOOK_AGAIN)); }
            match kwin.loaded().await {
                None if tries < TRIES => {
                    tries += 1;
                    again = Some(Duration::from_secs(1));
                }
                None => {}
                // off and not there: nothing to do, and nothing of the package is even read
                Some(false) if !on => unload_at = None,
                Some(loaded) => {
                    if known.as_ref().is_none_or(|(k, _)| *k != w) {
                        let manifest = w.package.clone();
                        let look = tokio::task::spawn_blocking(move || look_of(&manifest)).await.unwrap_or_default();
                        known = Some((w.clone(), look));
                    }
                    let changed = known.as_ref().is_some_and(|(w, look)| write(&file, &w.text(on, look)));
                    if loaded && (changed || first) { kwin.reconfigure().await; }
                    first = false;
                    if on {
                        unload_at = None;
                        if !loaded {
                            let ok = kwin.load().await;
                            if !ok && !told { eprintln!("kvarts-wmd: snow is on, but KWin has no effect {EFFECT}: it is not built (kwin/snow/build.sh) or KWin cannot run it"); }
                            told = !ok;
                        }
                    } else {
                        // a setting changed meanwhile does not start the wait again
                        let at = *unload_at.get_or_insert_with(|| Instant::now() + MELT);
                        let left = at.saturating_duration_since(Instant::now());
                        // the wish is looked at again right here: it may have come while KWin was answering
                        if left.is_zero() && !wish.has_changed().unwrap_or(false) {
                            kwin.unload().await;
                            unload_at = None;
                        } else {
                            again = Some(left);
                        }
                    }
                }
            }
        }
        let wait = async { match again { Some(t) => tokio::time::sleep(t).await, None => std::future::pending().await } };
        tokio::select! {
            r = wish.changed() => if r.is_err() { return },
            _ = wait => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Fake { loaded: bool, silent: u32, missing: bool, log: Vec<&'static str> }

    #[derive(Clone, Default)]
    struct Mock(Rc<RefCell<Fake>>);

    impl Mock {
        fn log(&self) -> Vec<&'static str> { std::mem::take(&mut self.0.borrow_mut().log) }
    }

    impl Kwin for Mock {
        async fn loaded(&self) -> Option<bool> {
            let mut f = self.0.borrow_mut();
            if f.silent > 0 { f.silent -= 1; return None }
            Some(f.loaded)
        }
        async fn load(&self) -> bool {
            let mut f = self.0.borrow_mut();
            f.log.push("load");
            f.loaded = !f.missing;
            f.loaded
        }
        async fn reconfigure(&self) { self.0.borrow_mut().log.push("reconfigure") }
        async fn unload(&self) {
            let mut f = self.0.borrow_mut();
            f.log.push("unload");
            f.loaded = false;
        }
    }

    struct Rig { kwin: Mock, tx: watch::Sender<Option<Wish>>, file: PathBuf, day: Rc<RefCell<Day>> }

    impl Rig {
        fn new(name: &str) -> Rig {
            let file = std::env::temp_dir().join(format!("kvarts-snow-{name}-{}.json", std::process::id()));
            let _ = std::fs::remove_file(&file);
            let (tx, rx) = watch::channel(None);
            let r = Rig { kwin: Mock::default(), tx, file, day: Rc::new(RefCell::new((12, 24))) };
            let day = r.day.clone();
            tokio::task::spawn_local(work(r.kwin.clone(), rx, r.file.clone(), move || (*day.borrow(), Duration::from_secs(3600))));
            r
        }
        fn wish(&self, weather: Value) { self.tx.send_replace(Some(Wish::read(&json!({ "weather": weather })))); }
        fn written(&self) -> Value { serde_json::from_str(&std::fs::read_to_string(&self.file).unwrap()).unwrap() }
    }

    /// lets the worker run; reading the package is real work on another thread, which the paused clock does not wait for
    async fn ms(n: u64) {
        for _ in 0..20 { tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(1))).await.unwrap(); }
        tokio::time::sleep(Duration::from_millis(n)).await;
        for _ in 0..20 { tokio::task::yield_now().await; }
    }

    fn run(test: impl Future<Output = ()>) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        tokio::task::LocalSet::new().block_on(&rt, test);
    }

    #[test]
    fn off_from_the_start_touches_nothing() {
        run(async {
            let r = Rig::new("off");
            r.wish(json!({}));
            ms(20_000).await;
            assert!(r.kwin.log().is_empty() && !r.file.exists());
        });
    }

    #[test]
    fn on_loads_a_change_reconfigures_and_off_unloads_after_the_melting() {
        run(async {
            let r = Rig::new("cycle");
            r.wish(json!({ "on": true }));
            ms(100).await;
            assert_eq!(r.kwin.log(), ["load"]);
            assert_eq!(r.written()["on"], true);
            r.wish(json!({ "on": true, "amount": 2 }));
            ms(100).await;
            assert_eq!(r.kwin.log(), ["reconfigure"]);
            assert_eq!(r.written()["amount"], 2.0);
            r.wish(json!({ "on": false, "amount": 2 }));
            ms(3000).await;
            assert_eq!(r.kwin.log(), ["reconfigure"]);
            assert_eq!(r.written()["on"], false);
            ms(2000).await;
            assert_eq!(r.kwin.log(), ["unload"]);
            std::fs::remove_file(&r.file).unwrap();
        });
    }

    #[test]
    fn switched_on_while_melting_it_stays() {
        run(async {
            let r = Rig::new("race");
            r.wish(json!({ "on": true }));
            ms(100).await;
            r.wish(json!({ "on": false }));
            ms(2000).await;
            r.wish(json!({ "on": true }));
            ms(20_000).await;
            assert_eq!(r.kwin.log(), ["load", "reconfigure", "reconfigure"]);
            assert_eq!(r.written()["on"], true);
            // and the next melting takes its full time again
            r.wish(json!({ "on": false }));
            ms(3000).await;
            assert_eq!(r.kwin.log(), ["reconfigure"]);
            std::fs::remove_file(&r.file).unwrap();
        });
    }

    #[test]
    fn waits_for_kwin_and_finds_it_again_after_a_restart() {
        run(async {
            let r = Rig::new("late");
            r.kwin.0.borrow_mut().silent = 5;
            r.wish(json!({ "on": true }));
            ms(2000).await;
            assert!(r.kwin.log().is_empty());
            ms(10_000).await;
            assert_eq!(r.kwin.log(), ["load"]);
            r.kwin.0.borrow_mut().loaded = false;
            r.tx.send_modify(|_| {});
            ms(100).await;
            assert_eq!(r.kwin.log(), ["load"]);
            std::fs::remove_file(&r.file).unwrap();
        });
    }

    #[test]
    fn a_missing_effect_is_not_asked_for_over_and_over() {
        run(async {
            let r = Rig::new("missing");
            r.kwin.0.borrow_mut().missing = true;
            r.wish(json!({ "on": true }));
            ms(60_000).await;
            assert_eq!(r.kwin.log(), ["load"]);
            std::fs::remove_file(&r.file).unwrap();
        });
    }

    #[test]
    fn the_day_turns_it_on_and_off() {
        run(async {
            let r = Rig::new("days");
            *r.day.borrow_mut() = (11, 30);
            r.wish(json!({ "on": true, "by_dates": true }));
            ms(1000).await;
            assert!(r.kwin.log().is_empty());
            *r.day.borrow_mut() = (12, 1);
            ms(601_000).await;
            assert_eq!(r.kwin.log(), ["load"]);
            *r.day.borrow_mut() = (3, 1);
            ms(610_000).await;
            assert_eq!(r.kwin.log(), ["reconfigure", "unload"]);
            std::fs::remove_file(&r.file).unwrap();
        });
    }

    #[test]
    fn days_over_new_year() {
        let winter = |d| in_days(d, (12, 1), (2, 28));
        assert!(winter((12, 1)) && winter((12, 31)) && winter((1, 1)) && winter((2, 28)));
        assert!(!winter((11, 30)) && !winter((2, 29)) && !winter((3, 1)) && !winter((7, 15)));
        let spring = |d| in_days(d, (3, 5), (4, 10));
        assert!(spring((3, 5)) && spring((4, 1)) && spring((4, 10)) && !spring((3, 4)) && !spring((4, 11)) && !spring((12, 31)));
        assert!(in_days((5, 5), (5, 5), (5, 5)) && !in_days((5, 6), (5, 5), (5, 5)));
        assert!(in_days((2, 29), (1, 1), (2, 31)) && !in_days((3, 1), (1, 1), (2, 31)), "31 February is the end of February");
    }

    #[test]
    fn nonsense_in_the_settings_becomes_the_default_or_the_limit() {
        let w = Wish::read(&json!({ "weather": { "on": "yes", "by_dates": true, "from_month": "13", "from_day": 0, "to_month": "3", "to_day": 15.0,
            "amount": 99, "wind": -7, "fps": "fast", "battery": "x" } }));
        assert!(!w.on);
        assert_eq!(w.days, Some(((12, 1), (3, 15))));
        let v = &w.values;
        assert_eq!((&v["amount"], &v["wind"], &v["fps"], &v["battery"]), (&json!(3.0), &json!(-1.0), &json!(30), &json!("piles")));
    }

    #[test]
    fn the_file_has_the_look_of_the_package() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/weather/kvarts/kvarts.toml");
        let w = Wish::read(&json!({ "weather": {}, "slots": { "weather": { "file": format!("file://{}", manifest.display()) } } }));
        assert_eq!(w.package, manifest);
        let v: Value = serde_json::from_str(&w.text(true, &look_of(&w.package))).unwrap();
        assert!(v["look"]["flakes"].as_array().unwrap().iter().all(|f| f.as_str().unwrap().starts_with('/')));
        assert_eq!((&v["on"], &v["battery"]), (&json!(true), &json!("piles")));
        assert!(look_of(Path::new("")).flakes.is_empty());
    }
}
