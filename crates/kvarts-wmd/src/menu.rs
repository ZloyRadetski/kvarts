//! Menus of programs drawn by the shell: our module inside the program (gtk/module4, qt/menu) ⇄ menu.sock ⇄ the desktop's process.
//!
//! The program keeps the keyboard and does the chosen action itself; only the look of the rows passes through here.
//! What a menu says is never logged. Only the program whose window is active may open one, so nothing in the background
//! can put a menu under the user's pointer. Whatever goes wrong, the program hears `Closed` or nothing, and shows its own.

use crate::Shared;
use kvarts_ipc::Client;
use kvarts_proto::{MenuCommand, MenuEvent, MenuRow};
use serde::Deserialize;
use std::{sync::{Arc, Mutex}, time::Duration};
use tokio::sync::{broadcast, oneshot};

const MAX_ROWS: usize = 512;
const MAX_DEPTH: usize = 6;
const MAX_TEXT: usize = 200;
/// the program shows its own menu after 250 ms (menu-client/kvarts-menu-client.h)
const PATIENCE: Duration = Duration::from_millis(80);

/// what KWin's script says at the moment of the click. It has also made the menu's window as hidden from recordings as
/// the active window is, before it answers.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Spot {
    /// of the active window
    pid: u32,
    /// the pointer, on the screen `output`
    x: i32,
    y: i32,
    output: String,
}

static WAITING: Mutex<Option<oneshot::Sender<Spot>>> = Mutex::new(None);

async fn spot(sh: &Shared) -> Option<Spot> {
    let (tx, rx) = oneshot::channel();
    *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    sh.cmd_tx.try_send(r#"{"cmd":"menu"}"#.to_string().into()).ok()?;
    tokio::time::timeout(PATIENCE, rx).await.ok()?.ok()
}

/// the script's answer
pub fn answer(json: &str) {
    let Ok(s) = serde_json::from_str::<Spot>(json) else { return };
    if let Some(tx) = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = tx.send(s);
    }
}

/// a menu within the limits, its texts on one line and of a bearable length; None = not one we show
fn tidy(rows: Vec<MenuRow>) -> Option<Vec<MenuRow>> {
    let rows = tidy_at(rows, 1)?;
    rows.iter().any(|r| r.id != 0 || !r.submenu.is_empty()).then_some(rows)
}

/// a name in an icon theme, never a path or an option
fn icon_name(s: String) -> String {
    let ok = s.len() <= 100 && s.starts_with(|c: char| c.is_ascii_alphanumeric()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c));
    if ok { s } else { String::new() }
}

/// rows that stand `depth` menus deep
fn tidy_at(rows: Vec<MenuRow>, depth: usize) -> Option<Vec<MenuRow>> {
    fn line(s: String) -> String {
        s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_TEXT).collect()
    }
    fn walk(rows: Vec<MenuRow>, depth: usize, left: &mut usize) -> Option<Vec<MenuRow>> {
        if rows.is_empty() { return Some(rows) }
        if depth > MAX_DEPTH || rows.len() > *left { return None }
        *left -= rows.len();
        rows.into_iter().map(|r| Some(MenuRow { text: line(r.text), shortcut: line(r.shortcut), icon: icon_name(r.icon), submenu: walk(r.submenu, depth + 1, left)?, ..r })).collect()
    }
    walk(rows, depth, &mut MAX_ROWS.clone())
}

/// the row `id` that a user can get to, and how deep it stands
fn find(rows: &mut [MenuRow], id: u32, depth: usize) -> Option<(&mut MenuRow, usize)> {
    rows.iter_mut().filter(|r| !r.disabled).find_map(|r| if r.id == id { Some((r, depth)) } else { find(&mut r.submenu, id, depth + 1) })
}

fn holds(rows: &mut [MenuRow], id: u32) -> bool {
    id != 0 && find(rows, id, 1).is_some_and(|(r, _)| r.submenu.is_empty() && !r.lazy)
}

struct Open {
    menu: u64,
    app: Client<MenuEvent>,
    rows: Vec<MenuRow>,
    shown: bool,
}

#[derive(Default)]
struct Menus {
    last: u64,
    host: Option<Client<MenuEvent>>,
    open: Option<Open>,
}

impl Menus {
    /// the menu that is up goes away; its program hears `say`
    fn end(&mut self, say: MenuEvent, tell_host: bool) {
        let Some(o) = self.open.take() else { return };
        if let Some(h) = self.host.as_ref().filter(|_| tell_host) { h.send(MenuEvent::Hide { menu: o.menu }) }
        o.app.send(say);
    }

    /// takes the place of whatever is open; the number to show it under
    fn begin(&mut self, app: &Client<MenuEvent>, rows: Vec<MenuRow>) -> Option<u64> {
        // a program inside a slot draws its menus with our controls already
        let rows = if app.slot.is_none() && self.host.is_some() { tidy(rows) } else { None };
        let Some(rows) = rows else { app.send(MenuEvent::Closed); return None };
        self.end(MenuEvent::Closed, true);
        self.last += 1;
        self.open = Some(Open { menu: self.last, app: app.clone(), rows, shown: false });
        Some(self.last)
    }

    /// the place is known: the host draws it, if it is still wanted and the asker is the program in front
    fn place(&mut self, menu: u64, at: Option<Spot>, rel: [i32; 4]) {
        let Some(o) = self.open.as_ref().filter(|o| o.menu == menu) else { return };
        match (at.filter(|s| s.pid != 0 && Some(s.pid) == o.app.pid), &self.host) {
            (Some(s), Some(h)) => h.send(MenuEvent::Show {
                menu, output: s.output, x: s.x.saturating_add(rel[0]), y: s.y.saturating_add(rel[1]), w: rel[2].max(0), h: rel[3].max(0), rows: o.rows.clone(),
            }),
            _ => self.end(MenuEvent::Closed, false),
        }
    }

    fn handle(&mut self, c: MenuCommand, from: &Client<MenuEvent>) {
        let host = self.host.as_ref().is_some_and(|h| h.id == from.id);
        let current = |menu: u64, o: &Option<Open>| host && o.as_ref().is_some_and(|o| o.menu == menu);
        let mine = self.open.as_ref().is_some_and(|o| o.app.id == from.id);
        match c {
            MenuCommand::Host => {
                if from.slot.as_deref().is_some_and(|s| s.split(',').any(|s| s == "wallpaper")) {
                    self.end(MenuEvent::Closed, false);
                    self.host = Some(from.clone());
                } else {
                    eprintln!("kvarts-wmd: refused: only the desktop's process may draw menus");
                }
            }
            MenuCommand::Shown { menu } if current(menu, &self.open) => {
                if let Some(o) = &mut self.open { o.shown = true; o.app.send(MenuEvent::Shown) }
            }
            MenuCommand::Pick { menu, id } if current(menu, &self.open) => {
                // only what the program itself offered, and only after it heard that the menu is up
                let ok = self.open.as_mut().is_some_and(|o| o.shown && holds(&mut o.rows, id));
                self.end(if ok { MenuEvent::Activate { id } } else { MenuEvent::Closed }, false)
            }
            MenuCommand::Expand { menu, id } if current(menu, &self.open) => {
                let Some(o) = &mut self.open else { return };
                if o.shown && id != 0 && find(&mut o.rows, id, 1).is_some_and(|(r, _)| r.lazy) { o.app.send(MenuEvent::Expand { id }) }
            }
            MenuCommand::Rows { id, rows } if mine => {
                let (Some(o), Some(h)) = (&mut self.open, &self.host) else { return };
                let Some((r, depth)) = find(&mut o.rows, id, 1).filter(|(r, _)| r.lazy) else { return };
                // over the limits: the submenu stays shut
                r.submenu = tidy_at(rows, depth + 1).unwrap_or_default();
                h.send(MenuEvent::Rows { menu: o.menu, id, rows: r.submenu.clone() });
            }
            MenuCommand::Dismissed { menu } if current(menu, &self.open) => self.end(MenuEvent::Closed, false),
            MenuCommand::Key { key } if mine => {
                if let (Some(o), Some(h)) = (&self.open, &self.host) { h.send(MenuEvent::Press { menu: o.menu, key }) }
            }
            MenuCommand::Close if mine => self.end(MenuEvent::Closed, true),
            _ => {}
        }
    }

    fn gone(&mut self, id: u64) {
        if self.host.as_ref().is_some_and(|h| h.id == id) {
            self.end(MenuEvent::Closed, false);
            self.host = None;
        } else if self.open.as_ref().is_some_and(|o| o.app.id == id) {
            self.end(MenuEvent::Closed, true);
        }
    }
}

pub async fn serve(sh: Arc<Shared>) -> anyhow::Result<()> {
    let menus = Arc::new(Mutex::new(Menus::default()));
    let (events, _) = broadcast::channel(1);
    let m = menus.clone();
    let on_cmd: kvarts_ipc::OnCommandFrom<MenuCommand, MenuEvent> = Arc::new(move |c, from| {
        let mut st = m.lock().unwrap_or_else(|e| e.into_inner());
        let MenuCommand::Open { x, y, w, h, rows } = c else { return st.handle(c, from) };
        let Some(menu) = st.begin(from, rows) else { return };
        let (m, sh) = (m.clone(), sh.clone());
        tokio::spawn(async move {
            let at = spot(&sh).await;
            m.lock().unwrap_or_else(|e| e.into_inner()).place(menu, at, [x, y, w, h]);
        });
    });
    let on_gone: kvarts_ipc::OnGone = Arc::new(move |id| menus.lock().unwrap_or_else(|e| e.into_inner()).gone(id));
    kvarts_ipc::serve_clients("menu", events, Arc::new(|| MenuEvent::Hello), on_cmd, on_gone).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use kvarts_proto::MenuKey;
    use tokio::sync::mpsc::UnboundedReceiver;

    type Rx = UnboundedReceiver<MenuEvent>;
    fn got(rx: &mut Rx) -> Vec<MenuEvent> { std::iter::from_fn(|| rx.try_recv().ok()).collect() }
    fn row(id: u32) -> MenuRow { MenuRow { id, text: format!("row {id}"), ..Default::default() } }
    fn app(id: u64, pid: u32) -> (Client<MenuEvent>, Rx) {
        let (mut c, rx) = Client::test(id, None);
        c.pid = Some(pid);
        (c, rx)
    }
    fn at(pid: u32) -> Option<Spot> { Some(Spot { pid, x: 100, y: 50, output: "DP-1".into() }) }
    fn hosted() -> (Menus, Client<MenuEvent>, Rx) {
        let mut m = Menus::default();
        let (h, rx) = Client::test(1, Some("wallpaper"));
        m.handle(MenuCommand::Host, &h);
        assert!(m.host.is_some());
        (m, h, rx)
    }

    #[test]
    fn a_menu_is_shown_and_its_row_comes_back() {
        let (mut m, h, mut hrx) = hosted();
        let (a, mut arx) = app(2, 7);
        let n = m.begin(&a, vec![row(1), row(2)]).unwrap();
        m.place(n, at(7), [-5, 3, 20, 10]);
        assert_eq!(got(&mut hrx), [MenuEvent::Show { menu: n, output: "DP-1".into(), x: 95, y: 53, w: 20, h: 10, rows: vec![row(1), row(2)] }]);
        m.handle(MenuCommand::Shown { menu: n }, &h);
        m.handle(MenuCommand::Key { key: MenuKey::Down }, &a);
        assert_eq!(got(&mut hrx), [MenuEvent::Press { menu: n, key: MenuKey::Down }]);
        m.handle(MenuCommand::Pick { menu: n, id: 2 }, &h);
        assert_eq!(got(&mut arx), [MenuEvent::Shown, MenuEvent::Activate { id: 2 }]);
        assert!(m.open.is_none());
    }

    #[test]
    fn a_program_that_is_not_in_front_shows_its_own() {
        for spot in [at(8), at(0), None] {
            let (mut m, _h, mut hrx) = hosted();
            let (a, mut arx) = app(2, 7);
            let n = m.begin(&a, vec![row(1)]).unwrap();
            m.place(n, spot, [0; 4]);
            assert_eq!(got(&mut arx), [MenuEvent::Closed]);
            assert!(got(&mut hrx).is_empty());
        }
    }

    #[test]
    fn nobody_draws_so_the_program_does() {
        let mut m = Menus::default();
        let (a, mut arx) = app(2, 7);
        assert!(m.begin(&a, vec![row(1)]).is_none());
        assert_eq!(got(&mut arx), [MenuEvent::Closed]);
    }

    #[test]
    fn only_the_desktop_draws_and_only_the_host_chooses() {
        let mut m = Menus::default();
        for slot in [None, Some("panel")] {
            m.handle(MenuCommand::Host, &Client::test(9, slot).0);
            assert!(m.host.is_none());
        }
        let (mut m, h, _hrx) = hosted();
        let (a, mut arx) = app(2, 7);
        let n = m.begin(&a, vec![row(1)]).unwrap();
        m.place(n, at(7), [0; 4]);
        m.handle(MenuCommand::Shown { menu: n }, &h);
        got(&mut arx);
        let (other, _o) = app(3, 7);
        m.handle(MenuCommand::Pick { menu: n, id: 1 }, &other);
        m.handle(MenuCommand::Close, &other);
        assert!(got(&mut arx).is_empty() && m.open.is_some());
    }

    #[test]
    fn a_row_that_cannot_be_chosen_is_not() {
        let off = MenuRow { disabled: true, ..row(1) };
        let sub = MenuRow { submenu: vec![row(3)], ..row(2) };
        for (id, ok) in [(1, false), (2, false), (3, true), (4, false)] {
            assert_eq!(holds(&mut [off.clone(), sub.clone()], id), ok, "{id}");
        }
    }

    #[test]
    fn a_menu_ends_with_its_program_with_the_host_and_with_the_next_menu() {
        let (mut m, h, mut hrx) = hosted();
        let (a, mut arx) = app(2, 7);
        let n = m.begin(&a, vec![row(1)]).unwrap();
        m.gone(a.id);
        assert_eq!(got(&mut hrx), [MenuEvent::Hide { menu: n }]);
        m.place(n, at(7), [0; 4]); // the late answer opens nothing
        assert!(got(&mut hrx).is_empty());
        got(&mut arx);
        m.begin(&a, vec![row(1)]).unwrap();
        let (b, mut brx) = app(3, 8);
        m.begin(&b, vec![row(1)]).unwrap();
        assert_eq!(got(&mut arx), [MenuEvent::Closed]);
        m.gone(h.id);
        assert_eq!(got(&mut brx), [MenuEvent::Closed]);
        assert!(m.host.is_none());
    }

    #[test]
    fn a_submenu_is_filled_when_it_is_opened() {
        let (mut m, h, mut hrx) = hosted();
        let (a, mut arx) = app(2, 7);
        let lazy = MenuRow { lazy: true, ..row(2) };
        let n = m.begin(&a, vec![row(1), lazy]).unwrap();
        m.place(n, at(7), [0; 4]);
        m.handle(MenuCommand::Shown { menu: n }, &h);
        got(&mut arx);
        got(&mut hrx);
        for id in [0, 1, 9] { m.handle(MenuCommand::Expand { menu: n, id }, &h) }
        assert!(got(&mut arx).is_empty(), "only a lazy row unfolds");
        m.handle(MenuCommand::Expand { menu: n, id: 2 }, &h);
        assert_eq!(got(&mut arx), [MenuEvent::Expand { id: 2 }]);
        m.handle(MenuCommand::Rows { id: 1, rows: vec![row(5)] }, &a);
        assert!(got(&mut hrx).is_empty());
        m.handle(MenuCommand::Rows { id: 2, rows: vec![row(3)] }, &a);
        assert_eq!(got(&mut hrx), [MenuEvent::Rows { menu: n, id: 2, rows: vec![row(3)] }]);
        m.handle(MenuCommand::Pick { menu: n, id: 3 }, &h);
        assert_eq!(got(&mut arx), [MenuEvent::Activate { id: 3 }]);
    }

    #[test]
    fn buttons_in_a_row_are_chosen_like_rows() {
        let mut rows = tidy(vec![MenuRow { strip: true, submenu: vec![row(1), MenuRow { disabled: true, ..row(2) }], ..Default::default() }]).unwrap();
        assert!(rows[0].strip && rows[0].submenu.len() == 2);
        assert!(holds(&mut rows, 1) && !holds(&mut rows, 2) && !holds(&mut rows, 0));
    }

    #[test]
    fn an_icon_is_a_name() {
        for (s, ok) in [("edit-copy", true), ("org.kde.dolphin", true), ("/etc/x.svg", false), ("../x", false), ("-x", false), ("", false)] {
            assert_eq!(!icon_name(s.into()).is_empty(), ok, "{s}");
        }
    }

    #[test]
    fn menus_over_the_limits_are_not_ours() {
        assert!(tidy(vec![row(1); MAX_ROWS]).is_some());
        assert!(tidy(vec![row(1); MAX_ROWS + 1]).is_none());
        assert!(tidy(vec![MenuRow { sep: true, ..Default::default() }]).is_none());
        let deep = |n| (0..n).fold(row(1), |r, _| MenuRow { submenu: vec![r], ..row(2) });
        assert!(tidy(vec![deep(MAX_DEPTH - 1)]).is_some());
        assert!(tidy(vec![deep(MAX_DEPTH)]).is_none());
        let long = tidy(vec![MenuRow { text: "a\nb".to_string() + &"я".repeat(500), ..row(1) }]).unwrap();
        assert!(long[0].text.starts_with("a b") && long[0].text.chars().count() == MAX_TEXT);
    }
}
