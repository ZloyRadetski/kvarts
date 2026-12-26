//! Shared fullscreen screen-selection overlay (`ScreenPick`): region, window, or output.
//! Reused by Screenshot portal, ScreenCast portal, and Kvarts' own screenshot/recording tool.
//! Hosted by `kvarts-slot@wallpaper` (`ScreenPickHost`); answers go only to the requester.

use kvarts_ipc::Client;
use kvarts_proto::{PickState, ScreenPickMode, ScreenPickRequest, ScreenPickResult, ShellCommand, ShellEvent};

const TITLE_MAX: usize = 120;

/// what another program wrote, fit to be shown
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(TITLE_MAX).collect()
}

struct Open {
    request: ScreenPickRequest,
    owner: Client<ShellEvent>,
    tag: String,
}

#[derive(Default)]
pub struct ScreenPicker {
    next: u64,
    host: Option<Client<ShellEvent>>,
    open: Option<Open>,
}

fn may_host(slot: Option<&str>) -> bool {
    slot.is_none_or(|s| s.split(',').any(|s| s == "wallpaper" || s == "all"))
}

fn normalize_modes(modes: Vec<ScreenPickMode>) -> Vec<ScreenPickMode> {
    let mut out = Vec::new();
    for m in modes {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    if out.is_empty() {
        out.extend([ScreenPickMode::Region, ScreenPickMode::Window, ScreenPickMode::Output]);
    }
    out
}

fn result_valid(modes: &[ScreenPickMode], r: &ScreenPickResult) -> bool {
    match r {
        ScreenPickResult::Region { output, w, h, .. } => {
            modes.contains(&ScreenPickMode::Region) && !output.is_empty() && *w > 0 && *h > 0
        }
        ScreenPickResult::Window { id, .. } => modes.contains(&ScreenPickMode::Window) && !id.is_empty(),
        ScreenPickResult::Output { name } => modes.contains(&ScreenPickMode::Output) && !name.is_empty(),
    }
}

impl ScreenPicker {
    /// Handles screen-picker commands; any other command is returned untouched.
    pub fn handle(&mut self, c: ShellCommand, from: &Client<ShellEvent>) -> Option<ShellCommand> {
        match c {
            ShellCommand::ScreenPickHost => {
                if may_host(from.slot.as_deref()) {
                    from.send(ShellEvent::ScreenPicker {
                        request: self.open.as_ref().map(|o| o.request.clone()),
                    });
                    self.host = Some(from.clone());
                } else {
                    eprintln!(
                        "kvarts-shelld: refused: slot {} may not host the screen picker",
                        from.slot.as_deref().unwrap_or_default()
                    );
                }
            }
            ShellCommand::ScreenPick { tag, modes, title, freeze, app, record } => {
                if self.host.is_none() {
                    from.send(ShellEvent::ScreenPicked {
                        tag,
                        result: None,
                        state: PickState::Unavailable,
                    });
                    return None;
                }
                if self.open.is_some() {
                    self.end(None, PickState::Cancel);
                }
                self.next += 1;
                let freeze = if !freeze.is_empty() && !freeze.contains("..") { freeze } else { String::new() };
                let request = ScreenPickRequest {
                    id: self.next,
                    modes: normalize_modes(modes),
                    title: clean(&title),
                    freeze,
                    app: app.map(|a| clean(&a)),
                    record,
                };
                self.show(Some(request.clone()));
                self.open = Some(Open { request, owner: from.clone(), tag });
            }
            ShellCommand::ScreenPickCancel { tag } => {
                if self.open.as_ref().is_some_and(|o| o.owner.id == from.id && o.tag == tag) {
                    self.end(None, PickState::Cancel);
                    self.show(None);
                }
            }
            ShellCommand::ScreenPickAnswer { id, result, state } => {
                if self.host.as_ref().is_none_or(|h| h.id != from.id) {
                    return None;
                }
                let Some(o) = self.open.as_ref().filter(|o| o.request.id == id) else {
                    return None;
                };
                match state {
                    PickState::Accept => {
                        let Some(res) = result.filter(|r| result_valid(&o.request.modes, r)) else {
                            return None;
                        };
                        self.end(Some(res), PickState::Accept);
                        self.show(None);
                    }
                    PickState::Cancel => {
                        self.end(None, PickState::Cancel);
                        self.show(None);
                    }
                    PickState::Live | PickState::Unavailable => {}
                }
            }
            ShellCommand::ShotEdit(shot) => {
                let host = self.host.as_ref().filter(|_| !shot.path.is_empty() && !shot.path.contains(".."));
                if let Some(h) = host {
                    h.send(ShellEvent::ShotEdit(shot));
                }
                // without an editor the picture would be lost: the sender then saves it itself
                from.send(ShellEvent::ShotTaken { ok: host.is_some() });
            }
            other => return Some(other),
        }
        None
    }

    pub fn gone(&mut self, id: u64) {
        if self.host.as_ref().is_some_and(|h| h.id == id) {
            self.host = None;
            if self.open.is_some() {
                self.end(None, PickState::Unavailable);
            }
        }
        if self.open.as_ref().is_some_and(|o| o.owner.id == id) {
            self.open = None;
            self.show(None);
        }
    }

    fn show(&self, request: Option<ScreenPickRequest>) {
        if let Some(h) = &self.host {
            h.send(ShellEvent::ScreenPicker { request });
        }
    }

    fn end(&mut self, result: Option<ScreenPickResult>, state: PickState) {
        if let Some(o) = self.open.take() {
            o.owner.send(ShellEvent::ScreenPicked { tag: o.tag, result, state });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_authorization_and_roundtrip() {
        let mut sp = ScreenPicker::default();
        let (bad, mut bad_rx) = Client::test(1, Some("panel"));
        sp.handle(ShellCommand::ScreenPickHost, &bad);
        assert!(bad_rx.try_recv().is_err());

        let (host, mut host_rx) = Client::test(2, Some("wallpaper"));
        sp.handle(ShellCommand::ScreenPickHost, &host);
        assert_eq!(host_rx.try_recv().unwrap(), ShellEvent::ScreenPicker { request: None });

        let (asker, mut asker_rx) = Client::test(3, None);
        sp.handle(
            ShellCommand::ScreenPick {
                tag: "t1".into(),
                modes: vec![ScreenPickMode::Region, ScreenPickMode::Output],
                title: "Shot".into(),
                freeze: String::new(),
                app: Some("disc\nord".into()),
                record: false,
            },
            &asker,
        );
        let ShellEvent::ScreenPicker { request: Some(req) } = host_rx.try_recv().unwrap() else {
            panic!("expected request");
        };
        assert_eq!(req.modes, vec![ScreenPickMode::Region, ScreenPickMode::Output]);
        assert_eq!(req.app.as_deref(), Some("discord"));

        // window result rejected because only region/output were requested
        sp.handle(
            ShellCommand::ScreenPickAnswer {
                id: req.id,
                result: Some(ScreenPickResult::Window { id: "w1".into(), title: "T".into(), output: "DP-1".into() }),
                state: PickState::Accept,
            },
            &host,
        );
        assert!(asker_rx.try_recv().is_err());

        // valid region result accepted
        let res = ScreenPickResult::Region { output: "DP-1".into(), x: 10, y: 20, w: 300, h: 200 };
        sp.handle(
            ShellCommand::ScreenPickAnswer { id: req.id, result: Some(res.clone()), state: PickState::Accept },
            &host,
        );
        assert_eq!(
            asker_rx.try_recv().unwrap(),
            ShellEvent::ScreenPicked { tag: "t1".into(), result: Some(res), state: PickState::Accept }
        );
        assert_eq!(host_rx.try_recv().unwrap(), ShellEvent::ScreenPicker { request: None });
    }

    #[test]
    fn unavailable_without_host_and_cleanup_on_disconnect() {
        let mut sp = ScreenPicker::default();
        let (asker, mut asker_rx) = Client::test(1, None);
        sp.handle(ShellCommand::ScreenPick { tag: "t".into(), modes: vec![], title: String::new(), freeze: String::new(), app: None, record: false }, &asker);
        assert_eq!(
            asker_rx.try_recv().unwrap(),
            ShellEvent::ScreenPicked { tag: "t".into(), result: None, state: PickState::Unavailable }
        );

        let (host, mut host_rx) = Client::test(2, Some("wallpaper"));
        sp.handle(ShellCommand::ScreenPickHost, &host);
        let _ = host_rx.try_recv();
        sp.handle(ShellCommand::ScreenPick { tag: "t2".into(), modes: vec![], title: String::new(), freeze: String::new(), app: None, record: false }, &asker);
        let _ = host_rx.try_recv();
        sp.gone(asker.id);
        assert_eq!(host_rx.try_recv().unwrap(), ShellEvent::ScreenPicker { request: None });
    }
}
