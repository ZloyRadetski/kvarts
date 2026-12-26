//! The JSON-lines server over real unix sockets in a private temp folder.
use kvarts_ipc::{blocking, grants, serve, serve_guarded, serve_clients, serve_only_slot, Guard};
use serde::{Deserialize, Serialize};
use std::{
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::broadcast,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Ev {
    Snapshot { n: u32 },
    Tick { n: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Cmd {
    Ping { n: u32 },
    Bump,
}

/// one folder for the whole test process; each test uses its own socket name
fn dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("kvarts-ipc-it-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        unsafe { std::env::set_var("KVARTS_RUNTIME_DIR", &d) };
        d
    })
    .clone()
}

async fn wait_for(path: &std::path::Path) {
    for _ in 0..300 {
        if path.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{} never appeared", path.display());
}

struct Daemon {
    events: broadcast::Sender<Ev>,
    got: Arc<Mutex<Vec<Cmd>>>,
    path: PathBuf,
}

async fn start(name: &str) -> Daemon {
    let d = dir();
    let (events, _) = broadcast::channel(16);
    let got = Arc::new(Mutex::new(vec![]));
    let g = got.clone();
    let ev = events.clone();
    let n = name.to_string();
    tokio::spawn(async move { serve(&n, ev, Arc::new(|| Ev::Snapshot { n: 7 }), Arc::new(move |c| g.lock().unwrap().push(c))).await });
    let path = d.join(format!("{name}.sock"));
    wait_for(&path).await;
    Daemon { events, got, path }
}

async fn eventually<T>(mut f: impl FnMut() -> Option<T>) -> T {
    for _ in 0..300 {
        if let Some(v) = f() {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("condition never held");
}

async fn connect(d: &Daemon) -> (tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>, tokio::net::unix::OwnedWriteHalf) {
    let (rd, wr) = UnixStream::connect(&d.path).await.unwrap().into_split();
    (BufReader::new(rd).lines(), wr)
}

#[tokio::test]
async fn a_new_client_gets_the_snapshot_first_then_live_events() {
    let d = start("t-snap").await;
    let (mut lines, _wr) = connect(&d).await;
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"snapshot","n":7}"#);
    d.events.send(Ev::Tick { n: 1 }).unwrap();
    d.events.send(Ev::Tick { n: 2 }).unwrap();
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"tick","n":1}"#);
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"tick","n":2}"#);
}

#[tokio::test]
async fn every_client_receives_every_event() {
    let d = start("t-many").await;
    let mut cs = vec![];
    for _ in 0..3 {
        let mut c = connect(&d).await;
        c.0.next_line().await.unwrap().unwrap();
        cs.push(c);
    }
    d.events.send(Ev::Tick { n: 9 }).unwrap();
    for (lines, _) in &mut cs {
        assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"tick","n":9}"#);
    }
}

#[tokio::test]
async fn commands_reach_the_handler_and_garbage_is_skipped() {
    let d = start("t-cmd").await;
    let (mut lines, mut wr) = connect(&d).await;
    lines.next_line().await.unwrap().unwrap();
    wr.write_all(b"not json\n{\"cmd\":\"nope\"}\n\n{\"cmd\":\"ping\",\"n\":3}\n{\"cmd\":\"bump\"}\n").await.unwrap();
    eventually(|| (d.got.lock().unwrap().len() == 2).then_some(())).await;
    assert_eq!(*d.got.lock().unwrap(), vec![Cmd::Ping { n: 3 }, Cmd::Bump]);
}

#[tokio::test]
async fn a_command_split_over_two_writes_is_reassembled() {
    let d = start("t-split").await;
    let (mut lines, mut wr) = connect(&d).await;
    lines.next_line().await.unwrap().unwrap();
    wr.write_all(b"{\"cmd\":\"pi").await.unwrap();
    wr.flush().await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    wr.write_all(b"ng\",\"n\":5}\n").await.unwrap();
    eventually(|| (!d.got.lock().unwrap().is_empty()).then_some(())).await;
    assert_eq!(d.got.lock().unwrap()[0], Cmd::Ping { n: 5 });
}

#[tokio::test]
async fn a_hung_up_client_does_not_hurt_the_others() {
    let d = start("t-hup").await;
    let gone = connect(&d).await;
    drop(gone);
    let (mut lines, mut wr) = connect(&d).await;
    lines.next_line().await.unwrap().unwrap();
    for n in 0..5 {
        d.events.send(Ev::Tick { n }).unwrap();
    }
    wr.write_all(b"{\"cmd\":\"bump\"}\n").await.unwrap();
    eventually(|| (!d.got.lock().unwrap().is_empty()).then_some(())).await;
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"tick","n":0}"#);
}

#[tokio::test]
async fn the_socket_is_private() {
    let d = start("t-perm").await;
    assert_eq!(std::fs::metadata(&d.path).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(dir()).unwrap().permissions().mode() & 0o077, 0, "the folder is ours alone");
}

#[tokio::test]
async fn a_stale_socket_file_is_replaced() {
    let path = dir().join("t-stale.sock");
    std::fs::write(&path, b"left over").unwrap();
    let (events, _) = broadcast::channel::<Ev>(4);
    tokio::spawn(async move { serve("t-stale", events, Arc::new(|| Ev::Snapshot { n: 1 }), Arc::new(|_: Cmd| {})).await });
    eventually(|| (std::fs::metadata(&path).ok()?.permissions().mode() & 0o777 == 0o600).then_some(())).await;
    let mut lines = BufReader::new(UnixStream::connect(&path).await.unwrap()).lines();
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"snapshot","n":1}"#);
}

#[tokio::test]
async fn blocking_snapshot_reads_the_first_line() {
    let _d = start("t-bsnap").await;
    let got: Option<Ev> = tokio::task::spawn_blocking(|| blocking::snapshot("t-bsnap", Duration::from_secs(2))).await.unwrap();
    assert_eq!(got, Some(Ev::Snapshot { n: 7 }));
}

#[tokio::test]
async fn blocking_snapshot_of_a_missing_daemon_is_none() {
    dir();
    let got: Option<Ev> = tokio::task::spawn_blocking(|| blocking::snapshot("no-such-daemon", Duration::from_millis(100))).await.unwrap();
    assert!(got.is_none());
}

#[tokio::test]
async fn blocking_call_sends_the_command_and_picks_an_answer() {
    let d = start("t-call").await;
    let events = d.events.clone();
    // a "reply": when the daemon gets Ping it broadcasts Tick{n}
    let got = d.got.clone();
    tokio::spawn(async move {
        loop {
            let c = got.lock().unwrap().last().cloned();
            if let Some(Cmd::Ping { n }) = c {
                let _ = events.send(Ev::Tick { n: n + 100 });
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    let r = tokio::task::spawn_blocking(|| {
        blocking::call("t-call", &Cmd::Ping { n: 1 }, Duration::from_secs(3), |e: Ev| match e {
            Ev::Tick { n } => Some(n),
            _ => None,
        })
    })
    .await
    .unwrap();
    assert_eq!(r, Some(101));
}

#[tokio::test]
async fn blocking_call_times_out_when_nothing_matches() {
    let _d = start("t-timeout").await;
    let t = std::time::Instant::now();
    let r = tokio::task::spawn_blocking(|| blocking::call("t-timeout", &Cmd::Bump, Duration::from_millis(400), |_: Ev| None::<()>)).await.unwrap();
    assert!(r.is_none());
    assert!(t.elapsed() >= Duration::from_millis(400) && t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
}

#[tokio::test]
async fn peer_handlers_get_this_clients_pid() {
    dir();
    let (events, _) = broadcast::channel::<Ev>(4);
    let pids = Arc::new(Mutex::new(vec![]));
    let p = pids.clone();
    let on_cmd = Arc::new(move |_: Cmd, from: &kvarts_ipc::Client<Ev>| {
        p.lock().unwrap().push(from.pid);
        from.send(Ev::Snapshot { n: 7 });
    });
    tokio::spawn(async move { serve_clients("t-peer", events, Arc::new(|| Ev::Snapshot { n: 0 }), on_cmd, Arc::new(|_| {})).await });
    let path = dir().join("t-peer.sock");
    wait_for(&path).await;
    let mut s = UnixStream::connect(&path).await.unwrap();
    s.write_all(b"{\"cmd\":\"bump\"}\n").await.unwrap();
    eventually(|| (!pids.lock().unwrap().is_empty()).then_some(())).await;
    assert_eq!(pids.lock().unwrap()[0], Some(std::process::id()));
}

#[tokio::test]
async fn a_process_that_is_not_the_named_slot_is_refused() {
    dir();
    let (events, _) = broadcast::channel::<Ev>(4);
    let ran = Arc::new(Mutex::new(0));
    let r = ran.clone();
    tokio::spawn(async move { serve_only_slot("t-only", "polkit", events, Arc::new(|| Ev::Snapshot { n: 0 }), Arc::new(move |_: Cmd| *r.lock().unwrap() += 1)).await });
    let path = dir().join("t-only.sock");
    wait_for(&path).await;
    let mut s = UnixStream::connect(&path).await.unwrap();
    let _ = s.write_all(b"{\"cmd\":\"bump\"}\n").await;
    let mut lines = BufReader::new(s).lines();
    // closed without a snapshot
    let first = tokio::time::timeout(Duration::from_secs(2), lines.next_line()).await.unwrap();
    assert!(matches!(first, Ok(None) | Err(_)), "{first:?}");
    assert_eq!(*ran.lock().unwrap(), 0);
}

#[tokio::test]
async fn the_guard_filters_events_for_clients_without_limits_only_when_it_says_so() {
    // a client that is not a slot process is never limited: the guard sees `may` answer true
    dir();
    let (events, _) = broadcast::channel::<Ev>(4);
    let guard = Guard::<Ev, Cmd> { command: |_| Some("windows.control"), event: |e, may| may("anything").then_some(e) };
    let ran = Arc::new(Mutex::new(0));
    let r = ran.clone();
    let ev = events.clone();
    tokio::spawn(async move { serve_guarded("t-guard", ev, Arc::new(|| Ev::Snapshot { n: 3 }), Arc::new(move |_| *r.lock().unwrap() += 1), guard).await });
    let path = dir().join("t-guard.sock");
    wait_for(&path).await;
    let (rd, mut wr) = UnixStream::connect(&path).await.unwrap().into_split();
    let mut lines = BufReader::new(rd).lines();
    assert_eq!(lines.next_line().await.unwrap().unwrap(), r#"{"type":"snapshot","n":3}"#);
    wr.write_all(b"{\"cmd\":\"bump\"}\n").await.unwrap();
    eventually(|| (*ran.lock().unwrap() == 1).then_some(())).await;
}

#[test]
fn grants_allow_unlisted_slots_and_listed_permissions_only() {
    let g = grants::Grants::from([("panel".to_string(), vec!["a".to_string(), "b".to_string()]), ("empty".to_string(), vec![])]);
    assert!(grants::allows(&g, Some("panel"), "a"));
    assert!(grants::allows(&g, Some("panel"), "b"));
    assert!(!grants::allows(&g, Some("panel"), "c"));
    assert!(!grants::allows(&g, Some("empty"), "a"), "a slot that declared nothing may do nothing");
    assert!(grants::allows(&g, Some("unlisted"), "c"));
    assert!(grants::allows(&g, None, "c"));
    assert!(grants::may(None, "anything"), "processes that are not slots are never limited");
}

#[test]
fn a_pid_that_is_not_quickshell_has_no_slot() {
    assert_eq!(grants::slot_of_pid(std::process::id() as i32), None);
    assert_eq!(grants::slot_of_pid(1), None);
    assert_eq!(grants::slot_of_pid(i32::MAX), None);
}
