//! The one picker window of the desktop (colour, font, application, icon, time zone). A client asks (`pick`), the window is shown by the picker host (the
//! process of the wallpaper slot, `pick_host`), and what the user does goes back to the asker alone. Nothing here
//! is broadcast. A second request ends the first; a connection that closes ends what it asked for or shows.
use kvarts_ipc::Client;
use kvarts_proto::{PickKind, PickRequest, PickState, ShellCommand, ShellEvent};

/// ready colours a request may bring
const PALETTE: usize = 48;
const TITLE: usize = 120;
const FAMILY: usize = 128;
const APP: usize = 255;
const ZONE: usize = 64;
const PATH: usize = 4096;

struct Open {
    request: PickRequest,
    owner: Client<ShellEvent>,
    tag: String,
    /// the latest value the host said
    last: String,
}

#[derive(Default)]
pub struct Picker {
    next: u64,
    host: Option<Client<ShellEvent>>,
    open: Option<Open>,
}

/// `#rrggbb` or `#rrggbbaa`
fn is_color(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|d| (d.len() == 6 || d.len() == 8) && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn valid(kind: PickKind, v: &str) -> bool {
    match kind {
        PickKind::Color => is_color(v),
        PickKind::Font => is_line(v, FAMILY),
        PickKind::Zone => is_line(v, ZONE) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-+".contains(&b)),
        PickKind::App => is_line(v, APP) && !v.contains('/'),
        PickKind::Icon => is_line(v, PATH) && (v.starts_with('/') || !v.contains('/')),
    }
}

fn is_line(v: &str, max: usize) -> bool {
    !v.is_empty() && v.chars().count() <= max && !v.chars().any(char::is_control)
}

/// Who may show the window and answer for the user: the wallpaper's process (a single-process shell is "all").
/// A UI process of another slot may only ask. A process of no slot is not limited (it is not a package).
fn may_host(slot: Option<&str>) -> bool {
    slot.is_none_or(|s| s.split(',').any(|s| s == "wallpaper" || s == "all"))
}

impl Picker {
    /// takes the picker's commands; any other command comes back
    pub fn handle(&mut self, c: ShellCommand, from: &Client<ShellEvent>) -> Option<ShellCommand> {
        match c {
            ShellCommand::PickHost => {
                if may_host(from.slot.as_deref()) {
                    from.send(ShellEvent::Picker { request: self.open.as_ref().map(|o| o.request.clone()) });
                    self.host = Some(from.clone());
                } else {
                    eprintln!("kvarts-shelld: refused: slot {} may not show the colour picker", from.slot.as_deref().unwrap_or_default());
                }
            }
            ShellCommand::Pick { tag, kind, value, alpha, mut palette, title } => {
                let value = if valid(kind, &value) { value } else { String::new() };
                if self.host.is_none() {
                    from.send(ShellEvent::Picked { tag, value, state: PickState::Unavailable });
                    return None;
                }
                // the same client asking again keeps what it saw; another one's request is taken away
                if let Some(o) = &self.open {
                    let state = if o.owner.id == from.id { PickState::Accept } else { PickState::Cancel };
                    self.end(state);
                }
                palette.retain(|c| is_color(c));
                palette.truncate(PALETTE);
                self.next += 1;
                let request = PickRequest { id: self.next, kind, value: value.clone(), alpha, palette, title: title.chars().take(TITLE).collect() };
                self.show(Some(request.clone()));
                self.open = Some(Open { request, owner: from.clone(), tag, last: value });
            }
            ShellCommand::PickCancel { tag } => {
                if self.open.as_ref().is_some_and(|o| o.owner.id == from.id && o.tag == tag) {
                    self.end(PickState::Cancel);
                    self.show(None);
                }
            }
            ShellCommand::PickAnswer { id, mut value, state } => {
                if self.host.as_ref().is_none_or(|h| h.id != from.id) {
                    return None;
                }
                let Some(o) = self.open.as_mut().filter(|o| o.request.id == id) else { return None };
                if state != PickState::Cancel {
                    if !valid(o.request.kind, &value) && value != o.request.value {
                        return None;
                    }
                    if o.request.kind == PickKind::Color && !o.request.alpha {
                        value.truncate(7);
                    }
                    o.last = value;
                }
                match state {
                    PickState::Live => o.owner.send(ShellEvent::Picked { tag: o.tag.clone(), value: o.last.clone(), state }),
                    PickState::Accept | PickState::Cancel => {
                        self.end(state);
                        self.show(None);
                    }
                    PickState::Unavailable => {}
                }
            }
            other => return Some(other),
        }
        None
    }

    /// a connection closed
    pub fn gone(&mut self, id: u64) {
        if self.host.as_ref().is_some_and(|h| h.id == id) {
            self.host = None;
            self.end(PickState::Cancel);
        }
        if self.open.as_ref().is_some_and(|o| o.owner.id == id) {
            self.open = None;
            self.show(None);
        }
    }

    fn show(&self, request: Option<PickRequest>) {
        if let Some(h) = &self.host {
            h.send(ShellEvent::Picker { request });
        }
    }

    /// tell the asker how it ended. Keeping what it started with is no change: that is a cancel.
    fn end(&mut self, state: PickState) {
        let Some(o) = self.open.take() else { return };
        let state = if state == PickState::Accept && o.last.eq_ignore_ascii_case(&o.request.value) { PickState::Cancel } else { state };
        let value = if state == PickState::Accept { o.last } else { o.request.value };
        o.owner.send(ShellEvent::Picked { tag: o.tag, value, state });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_and_icons_are_names_or_a_picture_path() {
        assert!(valid(PickKind::App, "org.kde.dolphin"));
        assert!(!valid(PickKind::App, "/usr/bin/true") && !valid(PickKind::App, "") && !valid(PickKind::App, "a\nb"));
        assert!(valid(PickKind::Icon, "firefox") && valid(PickKind::Icon, "/home/u/a b.png"));
        assert!(!valid(PickKind::Icon, "../x") && !valid(PickKind::Icon, "a/b"));
    }
    use tokio::sync::mpsc::UnboundedReceiver;

    type Rx = UnboundedReceiver<ShellEvent>;

    fn pick(tag: &str, color: &str) -> ShellCommand {
        ShellCommand::Pick { tag: tag.into(), kind: PickKind::Color, value: color.into(), alpha: false, palette: vec!["#112233".into(), "red".into()], title: "t".into() }
    }
    fn answer(id: u64, color: &str, state: PickState) -> ShellCommand {
        ShellCommand::PickAnswer { id, value: color.into(), state }
    }
    fn got(rx: &mut Rx) -> Vec<ShellEvent> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }
    fn picked(tag: &str, color: &str, state: PickState) -> ShellEvent {
        ShellEvent::Picked { tag: tag.into(), value: color.into(), state }
    }
    fn hosted() -> (Picker, Client<ShellEvent>, Rx) {
        let mut p = Picker::default();
        let (host, mut rx) = Client::test(1, Some("wallpaper"));
        p.handle(ShellCommand::PickHost, &host);
        assert_eq!(got(&mut rx), [ShellEvent::Picker { request: None }]);
        (p, host, rx)
    }

    #[test]
    fn without_a_host_the_asker_hears_so() {
        let mut p = Picker::default();
        let (a, mut rx) = Client::test(2, None);
        p.handle(pick("k", "#000000"), &a);
        assert_eq!(got(&mut rx), [picked("k", "#000000", PickState::Unavailable)]);
    }

    #[test]
    fn only_the_wallpaper_process_hosts_and_answers() {
        let mut p = Picker::default();
        let (panel, mut prx) = Client::test(3, Some("panel"));
        p.handle(ShellCommand::PickHost, &panel);
        assert!(got(&mut prx).is_empty() && p.host.is_none());
        let (mut p, _host, _hrx) = hosted();
        let (a, mut arx) = Client::test(2, None);
        p.handle(pick("k", "#000000"), &a);
        p.handle(answer(1, "#ff0000", PickState::Accept), &panel);
        assert!(got(&mut arx).is_empty());
    }

    #[test]
    fn live_then_accept_reaches_the_asker_alone() {
        let (mut p, host, mut hrx) = hosted();
        let (a, mut arx) = Client::test(2, Some("panel"));
        p.handle(pick("k", "#000000"), &a);
        let Some(ShellEvent::Picker { request: Some(r) }) = got(&mut hrx).pop() else { panic!() };
        assert_eq!((r.id, r.palette), (1, vec!["#112233".to_string()]));
        // no alpha asked: none given
        p.handle(answer(1, "#ff000080", PickState::Live), &host);
        p.handle(answer(1, "#00ff00", PickState::Accept), &host);
        assert_eq!(got(&mut arx), [picked("k", "#ff0000", PickState::Live), picked("k", "#00ff00", PickState::Accept)]);
        assert_eq!(got(&mut hrx), [ShellEvent::Picker { request: None }]);
        // late answers go nowhere
        p.handle(answer(1, "#0000ff", PickState::Live), &host);
        assert!(got(&mut arx).is_empty());
    }

    #[test]
    fn cancel_and_an_unchanged_accept_restore_the_old_colour() {
        let (mut p, host, _hrx) = hosted();
        let (a, mut arx) = Client::test(2, None);
        p.handle(pick("k", "#010203"), &a);
        p.handle(answer(1, "#ff0000", PickState::Live), &host);
        p.handle(answer(1, "#ff0000", PickState::Cancel), &host);
        assert_eq!(got(&mut arx).pop(), Some(picked("k", "#010203", PickState::Cancel)));
        p.handle(pick("k", "#010203"), &a);
        p.handle(answer(2, "#010203", PickState::Accept), &host);
        assert_eq!(got(&mut arx), [picked("k", "#010203", PickState::Cancel)]);
    }

    #[test]
    fn one_at_a_time() {
        let (mut p, host, _hrx) = hosted();
        let (a, mut arx) = Client::test(2, None);
        let (b, mut brx) = Client::test(3, None);
        p.handle(pick("a1", "#000000"), &a);
        p.handle(answer(1, "#ff0000", PickState::Live), &host);
        // the same asker again: the first keeps its colour
        p.handle(pick("a2", "#000000"), &a);
        assert_eq!(got(&mut arx).pop(), Some(picked("a1", "#ff0000", PickState::Accept)));
        // another asker: the first is cancelled
        p.handle(pick("b", "#ffffff"), &b);
        assert_eq!(got(&mut arx), [picked("a2", "#000000", PickState::Cancel)]);
        assert!(got(&mut brx).is_empty());
    }

    #[test]
    fn a_closed_connection_ends_the_request() {
        let (mut p, _host, mut hrx) = hosted();
        let (a, _arx) = Client::test(2, None);
        p.handle(pick("k", "#000000"), &a);
        got(&mut hrx);
        p.gone(2);
        assert_eq!(got(&mut hrx), [ShellEvent::Picker { request: None }]);
        let (b, mut brx) = Client::test(3, None);
        p.handle(pick("k", "#000000"), &b);
        p.gone(1);
        assert_eq!(got(&mut brx), [picked("k", "#000000", PickState::Cancel)]);
    }

    #[test]
    fn a_font_is_a_family_name_kept_whole() {
        let (mut p, host, _hrx) = hosted();
        let (a, mut arx) = Client::test(2, None);
        p.handle(ShellCommand::Pick { tag: "f".into(), kind: PickKind::Font, value: "Space Mono".into(), alpha: false, palette: vec![], title: String::new() }, &a);
        p.handle(answer(1, "bad\nname", PickState::Live), &host);
        p.handle(answer(1, "Noto Sans Display", PickState::Accept), &host);
        assert_eq!(got(&mut arx), [picked("f", "Noto Sans Display", PickState::Accept)]);
    }
}
