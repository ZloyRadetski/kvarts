//! What decides if and what the replay records: the settings, the windows, the lock screen.
use crate::{settings::Settings, Msg};
use futures_util::StreamExt;
use kvarts_proto::{ConfigEvent, Event, Window};
use std::{collections::HashMap, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    net::UnixStream,
    sync::{mpsc, watch},
};

type To = mpsc::UnboundedSender<Msg>;

async fn connect(name: &str) -> Option<Lines<BufReader<UnixStream>>> {
    let s = UnixStream::connect(kvarts_ipc::runtime_dir().join(name)).await.ok()?;
    Some(BufReader::new(s).lines())
}

pub async fn settings(to: To) {
    loop {
        if let Some(mut lines) = connect("config.sock").await {
            while let Ok(Some(l)) = lines.next_line().await {
                // previews are for the look of the shell, a recorder does not restart for them
                if let Ok(ConfigEvent::Snapshot { values, .. }) = serde_json::from_str(&l) {
                    let lang = values["locale"]["lang"].as_str().map(str::to_string);
                    let _ = to.send(Msg::Settings(Box::new(Settings::read(&values)), lang));
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// The windows, as much of them as is needed here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screens {
    /// id -> (is a game, its monitor)
    windows: HashMap<String, (bool, String)>,
    active: String,
    pointer: String,
}

impl Screens {
    fn put(&mut self, w: Window) -> bool {
        if let Some(cur) = self.windows.get_mut(&w.id) {
            if cur.0 == w.game && cur.1 == w.output {
                return false;
            }
            cur.0 = w.game;
            cur.1 = w.output;
            return true;
        }
        self.windows.insert(w.id, (w.game, w.output));
        true
    }

    /// true = something changed
    fn apply(&mut self, e: Event) -> bool {
        match e {
            Event::Snapshot { windows, active, pointer, .. } => {
                let mut next = HashMap::with_capacity(windows.len());
                for w in windows {
                    next.insert(w.id, (w.game, w.output));
                }
                let changed = next != self.windows || self.active != active || self.pointer != pointer;
                if changed {
                    self.windows = next;
                    self.active = active;
                    self.pointer = pointer;
                }
                changed
            }
            Event::Upsert { window } => self.put(window),
            Event::Remove { id } => self.windows.remove(&id).is_some(),
            Event::Active { id } => {
                if self.active == id {
                    false
                } else {
                    self.active = id;
                    true
                }
            }
            Event::Pointer { output } => {
                if self.pointer == output {
                    false
                } else {
                    self.pointer = output;
                    true
                }
            }
            _ => false,
        }
    }

    pub fn game(&self) -> bool {
        self.windows.values().any(|(g, _)| *g)
    }

    /// The monitor to record. `now` = the one recorded already: changing it wipes the buffer, so it stays unless a
    /// game runs only somewhere else.
    pub fn monitor(&self, now: Option<&str>) -> Option<String> {
        let mut games: Vec<&str> = self.windows.values().filter(|(g, o)| *g && !o.is_empty()).map(|(_, o)| o.as_str()).collect();
        games.sort();
        let active = self.windows.get(&self.active);
        let pick = if games.is_empty() {
            now.or(Some(self.pointer.as_str()).filter(|p| !p.is_empty())).or(active.map(|(_, o)| o.as_str()))
        } else {
            now.filter(|n| games.contains(n)).or(active.filter(|(g, _)| *g).map(|(_, o)| o.as_str())).or(games.first().copied())
        };
        pick.filter(|p| !p.is_empty()).map(str::to_string)
    }
}

/// the windows right now, without staying connected
pub async fn screens_now() -> Option<Screens> {
    let l = tokio::time::timeout(Duration::from_secs(2), async { connect("wm.sock").await?.next_line().await.ok()? }).await.ok()??;
    let mut s = Screens::default();
    s.apply(serde_json::from_str(&l).ok()?);
    Some(s)
}

/// follows the windows while `needed`: with the replay off nothing here wakes up
pub async fn screens(to: To, mut needed: watch::Receiver<bool>) {
    loop {
        if needed.wait_for(|n| *n).await.is_err() {
            return;
        }
        if let Some(mut lines) = connect("wm.sock").await {
            let mut s = Screens::default();
            loop {
                tokio::select! {
                    l = lines.next_line() => {
                        let Ok(Some(l)) = l else { break };
                        if serde_json::from_str(&l).is_ok_and(|e| s.apply(e)) {
                            let _ = to.send(Msg::Screens(s.clone()));
                        }
                    }
                    n = needed.wait_for(|n| !*n) => {
                        if n.is_err() { return }
                        break;
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// the lock screen (KWin answers for it)
pub async fn lock(to: To) {
    loop {
        let r: zbus::Result<()> = async {
            let bus = zbus::Connection::session().await?;
            let p = zbus::Proxy::new(&bus, "org.freedesktop.ScreenSaver", "/ScreenSaver", "org.freedesktop.ScreenSaver").await?;
            let mut changes = p.receive_signal("ActiveChanged").await?;
            let _ = to.send(Msg::Locked(p.call::<_, _, bool>("GetActive", &()).await?));
            while let Some(m) = changes.next().await {
                let _ = to.send(Msg::Locked(m.body().deserialize::<bool>()?));
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            eprintln!("kvarts-recordd: lock screen: {e}");
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(windows: &[(&str, bool, &str)], active: &str, pointer: &str) -> Screens {
        Screens { windows: windows.iter().map(|(i, g, o)| (i.to_string(), (*g, o.to_string()))).collect(), active: active.into(), pointer: pointer.into() }
    }

    #[test]
    fn the_monitor_follows_games_not_the_pointer() {
        assert_eq!(s(&[], "", "A").monitor(None).as_deref(), Some("A"));
        // the pointer went to the other monitor: the buffer stays
        assert_eq!(s(&[], "", "B").monitor(Some("A")).as_deref(), Some("A"));
        assert_eq!(s(&[("g", true, "B")], "", "A").monitor(Some("A")).as_deref(), Some("B"));
        assert_eq!(s(&[("g", true, "B"), ("h", true, "A")], "g", "A").monitor(Some("A")).as_deref(), Some("A"));
        assert_eq!(s(&[("g", true, "B"), ("h", true, "A")], "g", "A").monitor(None).as_deref(), Some("B"));
        assert_eq!(Screens::default().monitor(None), None);
    }

    #[test]
    fn only_real_changes_count() {
        let mut s = Screens::default();
        let w = Window { id: "1".into(), title: "a".into(), game: true, ..Default::default() };
        assert!(s.apply(Event::Upsert { window: w.clone() }) && s.game());
        assert!(!s.apply(Event::Upsert { window: Window { title: "b".into(), ..w } }));
        assert!(s.apply(Event::Remove { id: "1".into() }) && !s.game());
    }
}
