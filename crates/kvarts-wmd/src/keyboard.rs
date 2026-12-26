//! Keyboard layouts: KWin's `org.kde.keyboard` (D-Bus) <-> `Event::Layouts` / `Command::NextLayout` on
//! wm.sock. Driven by KWin's signals, no polling.
use crate::Shared;
use futures_util::StreamExt;
use kvarts_proto::{Event, Layout};
use std::{sync::Arc, time::Duration};
use zbus::{proxy, Connection};

// the names are KWin's own (lower camel case), not zbus' default
#[proxy(interface = "org.kde.KeyboardLayouts", default_service = "org.kde.keyboard", default_path = "/Layouts")]
trait Layouts {
    #[zbus(name = "getLayout")]
    fn layout(&self) -> zbus::Result<u32>;
    /// (short name, display name, long name)
    #[zbus(name = "getLayoutsList")]
    fn layouts_list(&self) -> zbus::Result<Vec<(String, String, String)>>;
    #[zbus(name = "switchToNextLayout")]
    fn switch_to_next_layout(&self) -> zbus::Result<bool>;
    #[zbus(name = "setLayout")]
    fn set_layout(&self, index: u32) -> zbus::Result<bool>;
    #[zbus(signal, name = "layoutChanged")]
    fn layout_changed(&self, index: u32) -> zbus::Result<()>;
    #[zbus(signal, name = "layoutListChanged")]
    fn layout_list_changed(&self) -> zbus::Result<()>;
}

#[derive(Clone)]
pub struct Keyboard {
    conn: Connection,
}

impl Keyboard {
    pub fn next(&self) {
        let c = self.conn.clone();
        tokio::spawn(async move {
            if let Ok(p) = LayoutsProxy::new(&c).await {
                let _ = p.switch_to_next_layout().await;
            }
        });
    }
    pub fn set(&self, index: u32) {
        let c = self.conn.clone();
        tokio::spawn(async move {
            if let Ok(p) = LayoutsProxy::new(&c).await {
                let _ = p.set_layout(index).await;
            }
        });
    }
}

/// read both, store them in the shared state and tell the clients if something changed
async fn refresh(p: &LayoutsProxy<'_>, sh: &Shared) -> zbus::Result<()> {
    let current = p.layout().await?;
    let layouts: Vec<Layout> = p
        .layouts_list()
        .await?
        .into_iter()
        .map(|(short, variant, name)| Layout { short, variant, name })
        .collect();
    let mut st = sh.state.lock().unwrap();
    if st.layout != current || st.layouts != layouts {
        st.layout = current;
        st.layouts = layouts.clone();
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            let short = layouts
                .get(current as usize)
                .map(|l| l.short.to_uppercase())
                .unwrap_or_default();
            let dir = std::path::PathBuf::from(dir).join("kvarts");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("layout"), short);
        }
        let _ = sh.events.send(Event::Layouts { current, layouts });
    }
    Ok(())
}

async fn watch(conn: &Connection, sh: &Shared) -> zbus::Result<()> {
    let p = LayoutsProxy::new(conn).await?;
    let mut changed = p.receive_layout_changed().await?;
    let mut list = p.receive_layout_list_changed().await?;
    let mut owner = p.inner().receive_owner_changed().await?;
    refresh(&p, sh).await?;
    loop {
        tokio::select! {
            s = changed.next() => { s.ok_or(zbus::Error::Failure("stream ended".into()))?; }
            s = list.next() => { s.ok_or(zbus::Error::Failure("stream ended".into()))?; }
            // KWin restarted: the layouts may differ
            s = owner.next() => { if s.ok_or(zbus::Error::Failure("stream ended".into()))?.is_none() { continue } }
        }
        refresh(&p, sh).await?;
    }
}

pub fn start(conn: Connection, sh: Arc<Shared>) -> Keyboard {
    let c = conn.clone();
    kvarts_ipc::alive::essential("keyboard layouts", async move {
        // KWin may not be up yet, or may restart: keep trying, often at first (the layout is on the taskbar)
        let mut tries = 0u32;
        loop {
            if let Err(e) = watch(&c, &sh).await {
                if tries % 20 == 19 {
                    eprintln!("kvarts-wmd: keyboard layouts: {e}");
                }
            }
            tries = tries.saturating_add(1);
            tokio::time::sleep(Duration::from_millis(if tries < 50 { 200 } else { 2000 })).await;
        }
    });
    Keyboard { conn }
}
