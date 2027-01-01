//! kvarts-searchd — what the launcher finds. Shell -> `search.sock` -> here: applications, files of the home
//! folder, Settings pages, system actions, a sum or a currency conversion. The UI only shows the results.
mod calc;
mod index;
mod matching;
mod money;

use index::{Entry, File, Lang};
use kvarts_proto::{Answer, Hit, SearchCommand, SearchEvent};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// id -> (times opened, last time)
type History = BTreeMap<String, (u32, u64)>;

#[derive(Default)]
struct Index {
    built: u64,
    /// when the catalog this was built with was written: at login configd may write it after we started
    catalog: Option<SystemTime>,
    lang: Lang,
    apps: Vec<Entry>,
    settings: Vec<Entry>,
    actions: Vec<Entry>,
    files: Arc<Vec<File>>,
}

fn catalog_time() -> Option<SystemTime> {
    std::fs::metadata(kvarts_ipc::runtime_dir().join("i18n.json")).and_then(|m| m.modified()).ok()
}

fn build() -> Index {
    // the time first: a catalog written while we read is read again next time
    let catalog = catalog_time();
    let lang = Lang::load();
    Index {
        built: now(),
        catalog,
        apps: index::apps(&lang),
        settings: index::settings(&lang),
        actions: index::actions(&lang),
        files: Arc::new(index::files(&home())),
        lang,
    }
}

struct Shared {
    index: Mutex<Index>,
    history: Mutex<History>,
    /// the newest query: an older one still being worked on is not worth sending
    latest: Mutex<u64>,
    events: broadcast::Sender<SearchEvent>,
    /// the newest query waiting for the worker (an older one is dropped: the latest wins)
    pending: Mutex<Option<(u64, String, String, usize)>>,
    wake: Condvar,
    /// one index build at a time
    building: Mutex<()>,
    /// a rate download is running
    fetching: AtomicBool,
    /// no new download before this time (unix seconds) after a failure, and why it failed
    fail_until: AtomicU64,
    fail_why: Mutex<String>,
    /// the currency question waiting for the rates
    want: Mutex<Option<Want>>,
    /// a history write is already scheduled
    write_scheduled: AtomicBool,
}

struct Want {
    seq: u64,
    ask: money::Ask,
    lang: Lang,
    hits: Vec<Hit>,
    cached: Option<money::Rates>,
}

const HISTORY_MAX: usize = 2000;
const FAIL_PAUSE: u64 = 60;

/// write a file whole or not at all, readable by the user only
pub fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let r = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn history_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state"));
    base.join("kvarts/launcher-history.json")
}

fn hit(e: &Entry) -> Hit {
    Hit { kind: e.kind.into(), id: e.id.clone(), name: e.name.clone(), detail: e.detail.clone(), icon: e.icon.clone() }
}

/// What was found, by reference: only the few that are shown are copied
#[derive(Clone, Copy)]
enum Found<'a> {
    Entry(&'a Entry),
    File(&'a File),
}

impl<'a> Found<'a> {
    fn name(self) -> &'a str {
        match self {
            Found::Entry(e) => &e.name,
            Found::File(f) => f.name(),
        }
    }

    fn hit(self) -> Hit {
        match self {
            Found::Entry(e) => hit(e),
            Found::File(f) => hit(&f.entry()),
        }
    }
}

fn search(ix: &Index, history: &History, recent: &[File], text: &str, filter: &str, limit: usize) -> Vec<Hit> {
    let q = matching::Query::new(text);
    let mut found: Vec<(u32, u64, Found)> = vec![];
    fn entries<'a>(q: &matching::Query, history: &History, found: &mut Vec<(u32, u64, Found<'a>)>, list: &'a [Entry], bonus: u32) {
        let used = |id: &str| history.get(id).map(|h| h.0.min(20) * 3).unwrap_or(0);
        for e in list {
            let s = if q.is_empty() { 1 } else { q.score(e.keys.iter().map(String::as_str), true) };
            if s > 0 {
                found.push((s + bonus + used(&e.id), history.get(&e.id).map(|h| h.1).unwrap_or(0), Found::Entry(e)));
            }
        }
    }
    fn files<'a>(q: &matching::Query, history: &History, found: &mut Vec<(u32, u64, Found<'a>)>, list: &'a [File], images: bool, penalty: u32) {
        let used = |id: &str| history.get(id).map(|h| h.0.min(20) * 3).unwrap_or(0);
        let mut name = String::new();
        for f in list {
            if images && !f.is_image() {
                continue;
            }
            let s = if q.is_empty() {
                1 + penalty
            } else {
                matching::norm_into(f.name(), &mut name);
                q.score([name.as_str()], false)
            };
            if s > penalty {
                found.push((s - penalty + used(&f.path), f.modified, Found::File(f)));
            }
        }
    }
    match filter {
        "app" => entries(&q, history, &mut found, &ix.apps, 0),
        "img" => files(&q, history, &mut found, &ix.files, true, 0),
        "file" => files(&q, history, &mut found, &ix.files, false, 0),
        "rec" => {
            let opened: Vec<&Entry> = ix.apps.iter().chain(&ix.settings).filter(|e| history.contains_key(&e.id)).collect();
            for e in opened {
                if q.is_empty() || q.score(e.keys.iter().map(String::as_str), true) > 0 {
                    found.push((1, history[&e.id].1, Found::Entry(e)));
                }
            }
            for f in recent {
                if q.is_empty() || q.score([matching::norm(f.name()).as_str()], false) > 0 {
                    found.push((1, history.get(&f.path).map(|h| h.1).unwrap_or(f.modified), Found::File(f)));
                }
            }
        }
        _ => {
            entries(&q, history, &mut found, &ix.apps, 40);
            if !q.is_empty() {
                entries(&q, history, &mut found, &ix.settings, 0);
                entries(&q, history, &mut found, &ix.actions, 20);
                if text.chars().count() >= 2 {
                    files(&q, history, &mut found, &ix.files, false, 150);
                }
            }
        }
    }
    // with nothing typed: what is used most, then by name (the sort is stable and apps come by name)
    let empty = q.is_empty() && filter != "rec" && filter != "img" && filter != "file";
    // equals go by name: picking the best few does not keep the order they were found in
    let cmp = |a: &(u32, u64, Found), b: &(u32, u64, Found)| {
        b.0.cmp(&a.0).then_with(|| if empty { std::cmp::Ordering::Equal } else { b.1.cmp(&a.1).then_with(|| a.2.name().cmp(b.2.name())) })
    };
    if !empty && found.len() > limit {
        // O(N) partial selection instead of O(N log N) full sort + merge buffer over up to 150k files
        found.select_nth_unstable_by(limit, cmp);
        found.truncate(limit);
    }
    found.sort_by(cmp);
    let mut hits: Vec<Hit> = found.iter().take(limit).map(|f| f.2.hit()).collect();
    // "Power" is always one step away
    if q.is_empty() && filter == "all" {
        if let Some(p) = ix.actions.iter().find(|a| a.id == "power") {
            hits.insert(0, hit(p));
        }
    }
    hits.truncate(limit);
    hits
}

fn home_currency(lang: &str) -> &'static str {
    match lang.split('_').next().unwrap_or_default() {
        "ru" => "RUB",
        "uk" => "UAH",
        "be" => "BYN",
        "kk" => "KZT",
        _ => "USD",
    }
}

/// the conversion, or that it has to wait for the rates
fn money_answer(rates: Option<&money::Rates>, ask: &money::Ask, lang: &Lang, error: Option<&str>) -> Answer {
    let pair = format!("{} {} → {}", calc::number(ask.amount), ask.from, ask.to);
    let a = |kind: &str, title: String, detail: String, copy: String| Answer { kind: kind.into(), title, detail, copy };
    match rates.and_then(|r| r.convert(ask).map(|v| (r, v))) {
        Some((r, v)) => {
            let short = if v.abs() >= 1.0 { format!("{v:.2}") } else { format!("{v:.4}") };
            let one = r.convert(&money::Ask { amount: 1.0, from: ask.from.clone(), to: ask.to.clone() }).unwrap_or(0.0);
            let age = (now().saturating_sub(r.fetched)) / 3600;
            let when = if age >= 24 { format!(" · {} {}", lang.tr("old rates, days:"), age / 24) } else { String::new() };
            a("money", format!("{short} {}", ask.to), format!("{pair} · 1 {} = {one:.4} {}{when} · Rates By Exchange Rate API", ask.from, ask.to), short)
        }
        None => match error {
            Some(e) => a("error", lang.tr("No exchange rates"), format!("{pair} · {e}"), String::new()),
            None => a("pending", lang.tr("Getting exchange rates…"), pair, String::new()),
        },
    }
}

fn query(sh: &Arc<Shared>, seq: u64, text: &str, filter: &str, limit: usize) {
    *sh.latest.lock().unwrap() = seq;
    // another language: the names are wrong, so this query waits for the new ones (one build at a time)
    if sh.index.lock().unwrap().catalog != catalog_time() {
        let _b = sh.building.lock().unwrap();
        if sh.index.lock().unwrap().catalog != catalog_time() {
            let new = build();
            *sh.index.lock().unwrap() = new;
        }
    }
    // the launcher was opened after a pause: look at the disk again, without keeping it waiting
    if now().saturating_sub(sh.index.lock().unwrap().built) > 60 {
        sh.index.lock().unwrap().built = now();
        let sh = sh.clone();
        std::thread::spawn(move || {
            if let Ok(_b) = sh.building.try_lock() {
                let new = build();
                *sh.index.lock().unwrap() = new;
            }
        });
    }
    let recent = if filter == "rec" { index::recent() } else { vec![] };
    let (hits, ask, lang) = {
        let ix = sh.index.lock().unwrap();
        let history = sh.history.lock().unwrap();
        let ask = (filter == "all").then(|| money::parse(text, home_currency(&ix.lang.code))).flatten();
        let lang = ask.as_ref().map(|_| ix.lang.clone());
        (search(&ix, &history, &recent, text, filter, limit.clamp(1, 40)), ask, lang)
    };
    if *sh.latest.lock().unwrap() != seq {
        return;
    }
    let send = |answer: Option<Answer>| {
        let _ = sh.events.send(SearchEvent::Results { seq, hits: hits.clone(), answer });
    };
    match ask {
        Some(ask) => {
            let lang = lang.unwrap_or_else(Lang::load);
            let cached = money::cached();
            let stale = cached.as_ref().is_none_or(|r| now().saturating_sub(r.fetched) > money::FRESH);
            let failing = stale && now() < sh.fail_until.load(Ordering::Relaxed);
            let why = failing.then(|| sh.fail_why.lock().unwrap().clone());
            send(Some(money_answer(cached.as_ref(), &ask, &lang, why.as_deref())));
            if stale && !failing {
                *sh.want.lock().unwrap() = Some(Want { seq, ask, lang, hits, cached });
                start_fetch(sh);
            }
        }
        None => send((filter == "all").then(|| calc::eval(text)).flatten().map(|v| {
            let n = calc::number(v);
            Answer { kind: "calc".into(), title: n.clone(), detail: text.trim().trim_end_matches('=').into(), copy: n }
        })),
    }
}

/// one download at a time, off the query thread; the answer goes to the newest waiting question
fn start_fetch(sh: &Arc<Shared>) {
    if sh.fetching.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let sh = sh.clone();
    std::thread::spawn(move || {
        let result = money::cached().filter(|r| now().saturating_sub(r.fetched) <= money::FRESH).map(Ok).unwrap_or_else(money::fetch);
        match &result {
            Ok(_) => sh.fail_until.store(0, Ordering::Relaxed),
            Err(e) => {
                *sh.fail_why.lock().unwrap() = e.clone();
                sh.fail_until.store(now() + FAIL_PAUSE, Ordering::Relaxed);
            }
        }
        let want = sh.want.lock().unwrap().take();
        sh.fetching.store(false, Ordering::Release);
        if let Some(w) = want {
            if *sh.latest.lock().unwrap() == w.seq {
                let answer = match &result {
                    Ok(r) => money_answer(Some(r), &w.ask, &w.lang, None),
                    Err(e) => money_answer(w.cached.as_ref(), &w.ask, &w.lang, Some(e)),
                };
                let _ = sh.events.send(SearchEvent::Results { seq: w.seq, hits: w.hits, answer: Some(answer) });
            }
        }
    });
}

/// drop the oldest entries until the map fits
fn trim(h: &mut History) {
    while h.len() > HISTORY_MAX {
        let Some(oldest) = h.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone()) else { break };
        h.remove(&oldest);
    }
}

fn known(sh: &Shared, id: &str) -> bool {
    {
        let ix = sh.index.lock().unwrap();
        if ix.apps.iter().chain(&ix.settings).chain(&ix.actions).any(|e| e.id == id) || ix.files.iter().any(|f| f.path == id) {
            return true;
        }
    }
    index::recent().iter().any(|f| f.path == id)
}

fn used(sh: &Arc<Shared>, id: String) {
    if !known(sh, &id) {
        return;
    }
    {
        let mut h = sh.history.lock().unwrap();
        let e = h.entry(id).or_default();
        *e = (e.0.saturating_add(1), now());
        trim(&mut h);
    }
    // writes are collected: one file write a few seconds after the last use
    if sh.write_scheduled.swap(true, Ordering::AcqRel) {
        return;
    }
    let sh = sh.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        sh.write_scheduled.store(false, Ordering::Release);
        let json = serde_json::to_string(&*sh.history.lock().unwrap()).unwrap_or_default();
        let _ = write_private(&history_file(), json.as_bytes());
    });
}

/// names of the user's files only reach a package that asked for them
fn seen(e: SearchEvent, may: &dyn Fn(&str) -> bool) -> Option<SearchEvent> {
    match e {
        SearchEvent::Results { seq, mut hits, answer } if !may("files.home") => {
            hits.retain(|h| !matches!(h.kind.as_str(), "file" | "folder" | "image"));
            Some(SearchEvent::Results { seq, hits, answer })
        }
        e => Some(e),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let (events, _) = broadcast::channel(16);
    let history = std::fs::read_to_string(history_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let sh = Arc::new(Shared { index: Mutex::default(), history: Mutex::new(history), latest: Mutex::default(),
        events: events.clone(),
        pending: Mutex::new(None),
        wake: Condvar::new(),
        building: Mutex::new(()),
        fetching: AtomicBool::new(false),
        fail_until: AtomicU64::new(0),
        fail_why: Mutex::new(String::new()),
        want: Mutex::new(None),
        write_scheduled: AtomicBool::new(false),
    });
    // one worker: queries come one at a time, and a newer one replaces one that has not started
    let w = sh.clone();
    std::thread::spawn(move || loop {
        let job = {
            let mut p = w.pending.lock().unwrap();
            while p.is_none() {
                p = w.wake.wait(p).unwrap();
            }
            p.take().unwrap()
        };
        query(&w, job.0, &job.1, &job.2, job.3);
    });
    // an application installed, removed or given another icon is found as it is now, not a minute later
    let w = sh.clone();
    kvarts_config::fswatch::watch("kvarts-searchd: applications", kvarts_config::icons::watched_entries, move || {
        let _b = w.building.lock().unwrap();
        let apps = index::apps(&Lang::load());
        w.index.lock().unwrap().apps = apps;
    });
    // the first index before the socket opens: a query must not find an empty one
    *sh.index.lock().unwrap() = build();
    let snapshot: kvarts_ipc::Snapshot<SearchEvent> = Arc::new(|| SearchEvent::Snapshot {});
    let s = sh.clone();
    let on_cmd: kvarts_ipc::OnCommand<SearchCommand> = Arc::new(move |c| {
        let sh = s.clone();
        match c {
            SearchCommand::Query { seq, text, filter, limit } => {
                *sh.latest.lock().unwrap() = seq;
                *sh.pending.lock().unwrap() = Some((seq, text, filter, limit));
                sh.wake.notify_one();
            }
            SearchCommand::Used { id, .. } => used(&sh, id),
        }
    });
    tokio::select! {
        r = kvarts_ipc::serve_guarded("search", events, snapshot, on_cmd, kvarts_ipc::Guard { command: |_| None, event: seen }) => r?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_capped_oldest_first() {
        let mut h: History = (0..HISTORY_MAX as u64 + 10).map(|i| (format!("id{i}"), (1, i))).collect();
        trim(&mut h);
        assert_eq!(h.len(), HISTORY_MAX);
        assert!(!h.contains_key("id0") && h.contains_key("id2009"));
    }

    #[test]
    fn private_atomic_write() {
        use std::os::unix::fs::PermissionsExt;
        let p = std::env::temp_dir().join(format!("kvarts-search-test-{}/x.json", std::process::id()));
        write_private(&p, b"{}").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn entry(kind: &'static str, id: &str, name: &str, keys: &[&str]) -> Entry {
        Entry { kind, id: id.into(), name: name.into(), detail: String::new(), icon: String::new(), keys: keys.iter().map(|s| s.to_string()).collect() }
    }
    fn file(path: &str, modified: u64) -> File {
        File { path: path.into(), dir: false, modified }
    }
    fn index() -> Index {
        Index {
            apps: vec![entry("app", "firefox", "Firefox", &["firefox", "browser"]), entry("app", "files", "Files", &["files"]), entry("app", "alacritty", "Alacritty", &["alacritty", "terminal"])],
            settings: vec![entry("setting", "wifi", "Wi-Fi", &["wi-fi", "network"])],
            actions: vec![entry("action", "power", "Power", &["power"]), entry("action", "lock", "Lock", &["lock"])],
            files: Arc::new(vec![file("/h/notes.txt", 5), file("/h/fire-plan.txt", 9), file("/h/pic.png", 1)]),
            ..Index::default()
        }
    }
    fn ids(h: &[Hit]) -> Vec<&str> {
        h.iter().map(|h| h.id.as_str()).collect()
    }

    #[test]
    fn empty_query_puts_power_first_then_apps_by_name_order() {
        let h = search(&index(), &History::new(), &[], "", "all", 50);
        assert_eq!(ids(&h), ["power", "firefox", "files", "alacritty"]);
    }

    #[test]
    fn limit_truncates() {
        assert_eq!(search(&index(), &History::new(), &[], "", "all", 2).len(), 2);
        assert!(search(&index(), &History::new(), &[], "", "all", 0).is_empty());
    }

    #[test]
    fn typing_finds_apps_before_files_and_settings() {
        let h = search(&index(), &History::new(), &[], "fire", "all", 50);
        assert_eq!(ids(&h)[0], "firefox");
        assert!(ids(&h).contains(&"/h/fire-plan.txt"));
    }

    #[test]
    fn single_letter_does_not_search_files() {
        let h = search(&index(), &History::new(), &[], "n", "all", 50);
        assert!(!ids(&h).iter().any(|i| i.starts_with("/h/")));
    }

    #[test]
    fn history_boosts_and_is_capped_at_twenty_uses() {
        let mut hist = History::new();
        hist.insert("files".into(), (1000, 1));
        let h = search(&index(), &hist, &[], "fi", "app", 50);
        assert_eq!(ids(&h)[0], "files");
        // 20 uses give the same boost as 1000
        let mut hist2 = History::new();
        hist2.insert("files".into(), (20, 1));
        assert_eq!(ids(&search(&index(), &hist2, &[], "fi", "app", 50)), ids(&h));
    }

    #[test]
    fn app_filter_excludes_everything_else() {
        let h = search(&index(), &History::new(), &[], "", "app", 50);
        assert!(h.iter().all(|h| h.kind == "app"));
        assert_eq!(h.len(), 3);
    }

    #[test]
    fn image_filter_only_images_and_file_filter_everything() {
        let img = search(&index(), &History::new(), &[], "", "img", 50);
        assert_eq!(ids(&img), ["/h/pic.png"]);
        let f = search(&index(), &History::new(), &[], "", "file", 50);
        assert_eq!(f.len(), 3);
    }

    #[test]
    fn file_search_is_newest_first_among_equal_scores() {
        let f = search(&index(), &History::new(), &[], "", "file", 50);
        assert_eq!(ids(&f)[0], "/h/fire-plan.txt");
    }

    #[test]
    fn recent_lists_only_opened_things_and_recent_files() {
        let mut hist = History::new();
        hist.insert("firefox".into(), (1, 100));
        hist.insert("wifi".into(), (1, 200));
        let recent = [file("/h/old.txt", 3)];
        let h = search(&index(), &hist, &recent, "", "rec", 50);
        assert_eq!(ids(&h), ["wifi", "firefox", "/h/old.txt"]);
    }

    #[test]
    fn recent_filter_applies_the_query() {
        let mut hist = History::new();
        hist.insert("firefox".into(), (1, 100));
        hist.insert("wifi".into(), (1, 200));
        let h = search(&index(), &hist, &[], "wifi", "rec", 50);
        assert_eq!(ids(&h), ["wifi"]);
    }

    #[test]
    fn nothing_matches_nothing() {
        assert!(search(&index(), &History::new(), &[], "qqqqqqq", "all", 50).is_empty());
    }

    #[test]
    fn wrong_layout_still_finds_the_app() {
        // "ашкуащч" is "firefox" typed on the Russian layout
        let h = search(&index(), &History::new(), &[], "ашкуащч", "all", 5);
        assert_eq!(ids(&h).first().copied(), Some("firefox"));
    }

    #[test]
    fn hit_copies_the_entry() {
        let e = entry("app", "a", "A", &[]);
        let h = hit(&e);
        assert_eq!((h.kind.as_str(), h.id.as_str(), h.name.as_str()), ("app", "a", "A"));
    }

    #[test]
    fn home_currency_by_language() {
        assert_eq!(home_currency("ru_RU"), "RUB");
        assert_eq!(home_currency("ru"), "RUB");
        assert_eq!(home_currency("uk_UA"), "UAH");
        assert_eq!(home_currency("be"), "BYN");
        assert_eq!(home_currency("kk_KZ"), "KZT");
        assert_eq!(home_currency("en_US"), "USD");
        assert_eq!(home_currency(""), "USD");
    }

    fn ask() -> money::Ask {
        money::Ask { amount: 10.0, from: "USD".into(), to: "EUR".into() }
    }

    #[test]
    fn money_answer_pending_and_error_without_rates() {
        let a = money_answer(None, &ask(), &Lang::default(), None);
        assert_eq!(a.kind, "pending");
        assert!(a.detail.contains("10 USD → EUR"));
        let a = money_answer(None, &ask(), &Lang::default(), Some("offline"));
        assert_eq!(a.kind, "error");
        assert!(a.detail.contains("offline"));
        assert!(a.copy.is_empty());
    }

    #[test]
    fn money_answer_with_rates() {
        let r = money::Rates { fetched: now(), rates: [("USD".into(), 1.0), ("EUR".into(), 0.5)].into() };
        let a = money_answer(Some(&r), &ask(), &Lang::default(), None);
        assert_eq!(a.kind, "money");
        assert_eq!(a.title, "5.00 EUR");
        assert_eq!(a.copy, "5.00");
        assert!(a.detail.contains("1 USD = 0.5000 EUR"));
        assert!(!a.detail.contains("old rates"));
    }

    #[test]
    fn money_answer_small_values_get_four_decimals_and_old_rates_are_flagged() {
        let r = money::Rates { fetched: now().saturating_sub(3 * 86400), rates: [("USD".into(), 1.0), ("EUR".into(), 0.5)].into() };
        let small = money::Ask { amount: 0.1, from: "USD".into(), to: "EUR".into() };
        let a = money_answer(Some(&r), &small, &Lang::default(), None);
        assert_eq!(a.title, "0.0500 EUR");
        assert!(a.detail.contains("old rates, days: 3"));
    }

    #[test]
    fn money_answer_unknown_currency_is_pending() {
        let r = money::Rates { fetched: now(), rates: [("USD".into(), 1.0)].into() };
        assert_eq!(money_answer(Some(&r), &ask(), &Lang::default(), None).kind, "pending");
    }

    fn results() -> SearchEvent {
        let h = |k: &str| Hit { kind: k.into(), id: k.into(), name: k.into(), detail: String::new(), icon: String::new() };
        SearchEvent::Results { seq: 7, hits: vec![h("app"), h("file"), h("folder"), h("image"), h("setting")], answer: None }
    }

    #[test]
    fn file_names_are_withheld_without_permission() {
        match seen(results(), &|_| false) {
            Some(SearchEvent::Results { seq, hits, .. }) => {
                assert_eq!(seq, 7);
                assert_eq!(hits.iter().map(|h| h.kind.as_str()).collect::<Vec<_>>(), ["app", "setting"]);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn file_names_pass_with_permission_and_snapshots_always() {
        match seen(results(), &|p| p == "files.home") {
            Some(SearchEvent::Results { hits, .. }) => assert_eq!(hits.len(), 5),
            e => panic!("{e:?}"),
        }
        assert!(matches!(seen(SearchEvent::Snapshot {}, &|_| false), Some(SearchEvent::Snapshot {})));
    }

    #[test]
    fn trim_keeps_the_newest_and_does_nothing_when_small() {
        let mut h: History = (0..5u64).map(|i| (format!("id{i}"), (1, i))).collect();
        trim(&mut h);
        assert_eq!(h.len(), 5);
        let mut h: History = (0..HISTORY_MAX as u64 + 1).map(|i| (format!("id{i}"), (1, 100 - i.min(100)))).collect();
        trim(&mut h);
        assert_eq!(h.len(), HISTORY_MAX);
    }

    #[test]
    fn write_private_replaces_content_and_creates_dirs() {
        let d = std::env::temp_dir().join(format!("kvarts-search-wp-{}", std::process::id()));
        let p = d.join("a/b/c.json");
        write_private(&p, b"one").unwrap();
        write_private(&p, b"two").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        let _ = std::fs::remove_dir_all(&d);
    }
}
