//! Wire-format regression tests: the JSON lines other processes (QML, scripts, old daemons) depend on.
use kvarts_proto::*;
use serde_json::{json, Value};

fn j<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap()
}

#[test]
fn commands_are_tagged_snake_case_with_cmd() {
    assert_eq!(j(&Command::NextLayout), json!({"cmd": "next_layout"}));
    assert_eq!(j(&Command::SetLayout { index: 2 }), json!({"cmd": "set_layout", "index": 2}));
    assert_eq!(j(&Command::Outputs), json!({"cmd": "outputs"}));
    assert_eq!(j(&Command::SetBrightness { id: "a".into(), percent: 5 }), json!({"cmd": "set_brightness", "id": "a", "percent": 5}));
    assert_eq!(j(&NotifCommand::DismissAll), json!({"cmd": "dismiss_all"}));
    assert_eq!(j(&NotifCommand::SetDnd { on: true }), json!({"cmd": "set_dnd", "on": true}));
    assert_eq!(j(&ClipCommand::Clear), json!({"cmd": "clear"}));
    assert_eq!(j(&NetCommand::InstallShellIntegration), json!({"cmd": "install_shell_integration"}));
}

#[test]
fn events_are_tagged_snake_case_with_type() {
    assert_eq!(j(&Event::Remove { id: "w1".into() })["type"], "remove");
    assert_eq!(j(&Event::OutputsApplied { ok: true }), json!({"type": "outputs_applied", "ok": true}));
    assert_eq!(j(&ClipEvent::Items { items: vec![] }), json!({"type": "items", "items": []}));
    assert_eq!(j(&SearchEvent::Snapshot {}), json!({"type": "snapshot"}));
    assert_eq!(j(&SessionEvent::Snapshot { poweroff_at: None, awake: None, stay: None }), json!({"type": "snapshot", "poweroff_at": null, "awake": null, "stay": null}));
}

#[test]
fn session_commands_round_trip() {
    for c in [
        SessionCommand::Lock,
        SessionCommand::Logout,
        SessionCommand::Suspend,
        SessionCommand::Hibernate,
        SessionCommand::Reboot,
        SessionCommand::Poweroff,
        SessionCommand::StayAwake { what: None },
        SessionCommand::PoweroffIn { seconds: 90 },
        SessionCommand::Fortnite,
        SessionCommand::CancelTimer,
    ] {
        let back: SessionCommand = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
    assert_eq!(j(&SessionCommand::PoweroffIn { seconds: 5 }), json!({"cmd": "poweroff_in", "seconds": 5}));
}

#[test]
fn window_tolerates_missing_and_unknown_fields() {
    let w: Window = serde_json::from_str(r#"{"id":"1","title":"t","future_field":42}"#).unwrap();
    assert_eq!(w.id, "1");
    assert_eq!(w.title, "t");
    assert!(!w.minimized);
    assert_eq!((w.x, w.y, w.w, w.h), (0, 0, 0, 0));
    assert!(w.desktops.is_empty());
    let empty: Window = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Window::default());
}

#[test]
fn snapshot_from_an_old_daemon_without_layouts_parses() {
    let e: Event = serde_json::from_str(r#"{"type":"snapshot","windows":[],"active":""}"#).unwrap();
    match e {
        Event::Snapshot { windows, active, current_layout, layouts, pointer, expected, desktops, current_desktop } => {
            assert!(windows.is_empty() && active.is_empty() && layouts.is_empty() && pointer.is_empty() && expected.is_empty() && desktops.is_empty() && current_desktop.is_empty());
            assert_eq!(current_layout, 0);
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn shortcut_output_is_optional() {
    let e: Event = serde_json::from_str(r#"{"type":"shortcut","name":"x"}"#).unwrap();
    assert!(matches!(e, Event::Shortcut { ref name, ref output } if name == "x" && output.is_empty()));
}

#[test]
fn unknown_tags_are_errors_not_panics() {
    assert!(serde_json::from_str::<Event>(r#"{"type":"nope"}"#).is_err());
    assert!(serde_json::from_str::<Command>(r#"{"cmd":"nope"}"#).is_err());
    assert!(serde_json::from_str::<Command>(r#"{"cmd":"close"}"#).is_err(), "missing id");
    assert!(serde_json::from_str::<Command>("not json").is_err());
}

#[test]
fn output_defaults_are_a_sane_screen() {
    let o = Output::default();
    assert_eq!(o.scale, 1.0);
    assert_eq!(o.rotation, "none");
    let parsed: Output = serde_json::from_str(r#"{"name":"DP-1"}"#).unwrap();
    assert_eq!(parsed.name, "DP-1");
    assert_eq!(parsed.scale, 1.0, "a missing scale must not become 0");
    assert_eq!(parsed.rotation, "none");
    assert_eq!(parsed.picture, Picture::default());
}

#[test]
fn output_round_trips_with_picture() {
    let o = Output {
        name: "HDMI-A-1".into(),
        title: "Vendor Model".into(),
        enabled: true,
        x: -1920,
        y: 10,
        mode: "m1".into(),
        scale: 1.25,
        rotation: "left".into(),
        priority: 1,
        modes: vec![OutputMode { id: "m1".into(), w: 2560, h: 1440, hz: 143.97 }],
        picture: Picture { hdr: Some(true), wcg: None, sdr_brightness: Some(203), brightness: None, vrr: Some("automatic".into()), rgb_range: None },
    };
    let back: Output = serde_json::from_value(j(&o)).unwrap();
    assert_eq!(back, o);
}

#[test]
fn configure_outputs_command_round_trips() {
    let c = Command::ConfigureOutputs { outputs: vec![Output { name: "DP-2".into(), ..Output::default() }] };
    let back: Command = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    match back {
        Command::ConfigureOutputs { outputs } => assert_eq!(outputs[0].name, "DP-2"),
        _ => panic!(),
    }
}

#[test]
fn history_item_flattens_the_notification() {
    let h = HistoryItem { notification: Notification { id: 7, app: "a".into(), summary: "s".into(), ..Default::default() }, time: 100, seen: true };
    let v = j(&h);
    assert_eq!(v["id"], 7);
    assert_eq!(v["summary"], "s");
    assert_eq!(v["time"], 100);
    assert!(v.get("notification").is_none());
    let back: HistoryItem = serde_json::from_value(v).unwrap();
    assert_eq!(back, h);
}

#[test]
fn notification_defaults_when_fields_missing() {
    let n: Notification = serde_json::from_str(r#"{"id":3,"summary":"hi"}"#).unwrap();
    assert_eq!(n.id, 3);
    assert_eq!(n.timeout_ms, 0);
    assert!(n.actions.is_empty() && !n.has_default);
}

#[test]
fn config_set_omits_absent_screen_and_reads_it_back() {
    let c = ConfigCommand::Set { key: "dock.margin".into(), value: json!(8), screen: None };
    assert_eq!(j(&c), json!({"cmd": "set", "key": "dock.margin", "value": 8}));
    let c = ConfigCommand::Set { key: "k".into(), value: json!("v"), screen: Some("DP-1".into()) };
    assert_eq!(j(&c)["screen"], "DP-1");
    let r: ConfigCommand = serde_json::from_str(r#"{"cmd":"reset","key":"a"}"#).unwrap();
    assert!(matches!(r, ConfigCommand::Reset { screen: None, .. }));
    let p = ConfigCommand::Profile { name: "work".into(), copy_from: None };
    assert_eq!(j(&p), json!({"cmd": "profile", "name": "work"}));
    let p: ConfigCommand = serde_json::from_str(r#"{"cmd":"profile","name":"n","copy_from":"d"}"#).unwrap();
    assert!(matches!(p, ConfigCommand::Profile { copy_from: Some(ref s), .. } if s == "d"));
}

#[test]
fn config_event_keeps_arbitrary_values() {
    let e = ConfigEvent::Snapshot { values: json!({"a.b": [1, 2], "c": null}), preview: Default::default() };
    let back: ConfigEvent = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
    match back {
        ConfigEvent::Snapshot { values, preview } => {
            assert_eq!(values["a.b"][1], 2);
            assert!(preview.is_empty());
        }
        ConfigEvent::Preview(_) => panic!("not a preview"),
    }
}

#[test]
fn shell_commands_round_trip() {
    for c in [
        ShellCommand::Toggle { popup: "menu".into() },
        ShellCommand::Set { popup: "menu".into(), open: false },
        ShellCommand::Alive { slot: "panel".into(), pid: 42 },
        ShellCommand::LoadFailed { slot: "s".into(), url: "u".into(), reason: "r".into() },
        ShellCommand::SlotFailed { slot: "s".into() },
    ] {
        let back: ShellCommand = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}

#[test]
fn auth_request_defaults() {
    let r: AuthRequest = serde_json::from_str(r#"{"id":5}"#).unwrap();
    assert_eq!(r.id, 5);
    assert!(!r.secret && !r.waiting && !r.failed);
    assert!(r.users.is_empty());
    let e = AuthEvent::Snapshot { request: None };
    assert_eq!(j(&e), json!({"type": "snapshot", "request": null}));
}

#[test]
fn auth_commands_parse() {
    let c: AuthCommand = serde_json::from_str(r#"{"cmd":"submit","id":1,"text":"pw"}"#).unwrap();
    assert!(matches!(c, AuthCommand::Submit { id: 1, ref text } if text == "pw"));
    assert!(matches!(serde_json::from_str::<AuthCommand>(r#"{"cmd":"cancel","id":2}"#).unwrap(), AuthCommand::Cancel { id: 2 }));
    assert!(matches!(serde_json::from_str::<AuthCommand>(r#"{"cmd":"select_user","id":2,"user":1}"#).unwrap(), AuthCommand::SelectUser { id: 2, user: 1 }));
}

#[test]
fn wifi_password_never_appears_in_debug_output() {
    let s = NmShare { ssid: "Home".into(), password: "hunter2-secret".into(), qr: vec!["##".into()] };
    let dbg = format!("{s:?}");
    assert!(dbg.contains("Home"));
    assert!(!dbg.contains("hunter2-secret"), "{dbg}");
    let st = NmState { share: Some(s), ..Default::default() };
    assert!(!format!("{st:?}").contains("hunter2-secret"));
}

#[test]
fn nm_state_defaults_and_partial_input() {
    let st: NmState = serde_json::from_str(r#"{"available":true,"links":[{"id":"1","signal":70}]}"#).unwrap();
    assert!(st.available && !st.wifi);
    assert_eq!(st.links[0].signal, 70);
    assert!(st.share.is_none());
    assert!(matches!(serde_json::from_str::<NmCommand>(r#"{"cmd":"connect","ssid":"a","device":"d","password":null}"#).unwrap(), NmCommand::Connect { password: None, .. }));
}

#[test]
fn bt_answer_code_is_optional() {
    let c: BtCommand = serde_json::from_str(r#"{"cmd":"answer","ok":true}"#).unwrap();
    assert!(matches!(c, BtCommand::Answer { ok: true, ref code } if code.is_empty()));
    let d: BtDevice = serde_json::from_str(r#"{"address":"AA","battery":80}"#).unwrap();
    assert_eq!(d.battery, Some(80));
    assert!(!d.connected);
}

#[test]
fn bt_done_event_round_trips() {
    let e = BtEvent::Done { address: "AA".into(), ok: false, error: "x".into() };
    let v = j(&e);
    assert_eq!(v["type"], "done");
    let back: BtEvent = serde_json::from_value(v).unwrap();
    assert!(matches!(back, BtEvent::Done { ok: false, .. }));
}

#[test]
fn net_snapshot_optional_fields() {
    let e: NetEvent = serde_json::from_str(r#"{"type":"snapshot","mode":"manual","active":true,"summary":"s"}"#).unwrap();
    match e {
        NetEvent::Snapshot { last_check, env, .. } => {
            assert!(last_check.is_none());
            assert!(env.is_empty());
        }
        _ => panic!(),
    }
    let e: NetEvent = serde_json::from_str(r#"{"type":"snapshot","mode":"m","active":false,"summary":"","env":{"http_proxy":null,"no_proxy":"x"}}"#).unwrap();
    match e {
        NetEvent::Snapshot { env, .. } => {
            assert_eq!(env["http_proxy"], None);
            assert_eq!(env["no_proxy"].as_deref(), Some("x"));
        }
        _ => panic!(),
    }
}

#[test]
fn search_query_and_results() {
    let c: SearchCommand = serde_json::from_str(r#"{"cmd":"query","seq":9,"text":"fire","filter":"apps","limit":8}"#).unwrap();
    assert!(matches!(c, SearchCommand::Query { seq: 9, limit: 8, .. }));
    let e = SearchEvent::Results { seq: 1, hits: vec![], answer: None };
    assert_eq!(j(&e), json!({"type": "results", "seq": 1, "hits": [], "answer": null}));
}

#[test]
fn clip_defaults_to_text_kind() {
    let c: ClipCommand = serde_json::from_str(r#"{"cmd":"push","text":"hello"}"#).unwrap();
    assert!(matches!(c, ClipCommand::Push { ref kind, ref path, .. } if kind == "text" && path.is_empty()));
    let it: ClipItem = serde_json::from_str(r#"{"id":1,"text":"a","time":2,"pinned":false}"#).unwrap();
    assert_eq!(it.kind, "text");
    assert_eq!(it.path, "");
    assert!(serde_json::from_str::<ClipItem>(r#"{"id":1}"#).is_err(), "id/text/time/pinned are required");
}

#[test]
fn line_framing_has_no_embedded_newlines() {
    // the transport is one JSON object per line: newlines in strings must be escaped
    let e = Event::Thumb { id: "a\nb".into(), path: "p\r\nq".into() };
    let s = serde_json::to_string(&e).unwrap();
    assert!(!s.contains('\n') && !s.contains('\r'));
    let back: Event = serde_json::from_str(&s).unwrap();
    assert!(matches!(back, Event::Thumb { ref id, .. } if id == "a\nb"));
}

#[test]
fn a_preview_is_a_flat_message_and_an_empty_one_leaves_no_trace_in_the_snapshot() {
    let c: ConfigCommand = serde_json::from_str(r##"{"cmd":"preview","values":{"theme.colors.accent":"#fff"}}"##).unwrap();
    let ConfigCommand::Preview(p) = c else { panic!() };
    assert_eq!(p.values["theme.colors.accent"], "#fff");
    let line = serde_json::to_string(&ConfigEvent::Preview(p)).unwrap();
    assert!(line.starts_with(r#"{"type":"preview","values":"#), "{line}");
    let snapshot = serde_json::to_string(&ConfigEvent::Snapshot { values: json!({}), preview: Default::default() }).unwrap();
    assert_eq!(snapshot, r#"{"type":"snapshot","values":{}}"#);
}

#[test]
fn file_commands_and_events_round_trip() {
    let c: FileCommand = serde_json::from_str(r#"{"cmd":"pick_file","tag":"t1","what":"image","start":"/tmp"}"#).unwrap();
    assert!(matches!(c, FileCommand::PickFile { ref tag, mode: FileMode::Open, ref preset, ref start, .. } if tag == "t1" && preset == "image" && start == "/tmp"));
    let b: FileCommand = serde_json::from_str(r#"{"cmd":"browse","seq":3,"dir":"/home"}"#).unwrap();
    assert!(matches!(b, FileCommand::Browse { seq: 3, dirs_first: true, .. }));
    let ev = FileEvent::FilePicked { tag: "t1".into(), path: "/a.png".into(), paths: vec!["/a.png".into()], state: PickState::Accept, current_filter: String::new(), choices: Default::default() };
    let back: FileEvent = serde_json::from_str(&serde_json::to_string(&ev).unwrap()).unwrap();
    assert_eq!(back, ev);
}
