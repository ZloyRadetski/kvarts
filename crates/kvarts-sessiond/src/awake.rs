//! Who holds sleep back: the `KeepAwake` elements of the shell (one per connection, gone with it) and programs
//! that ask `org.freedesktop.PowerManagement.Inhibit`, which PowerDevil answers in Plasma, and the user's own switch.

use futures_util::StreamExt;
use kvarts_proto::Awake;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Default)]
pub struct Holders {
    shell: HashMap<u64, Awake>,
    /// cookie -> the bus name that asked
    programs: HashMap<u32, String>,
    cookie: u32,
    /// the user's own switch: stays when the element that set it is gone
    pub stay: Option<Awake>,
}

impl Holders {
    pub fn set(&mut self, client: u64, what: Option<Awake>) {
        match what {
            Some(w) => self.shell.insert(client, w),
            None => self.shell.remove(&client),
        };
    }
    pub fn add(&mut self, owner: &str) -> u32 {
        self.cookie = self.cookie.wrapping_add(1).max(1);
        self.programs.insert(self.cookie, owner.to_string());
        self.cookie
    }
    /// only its owner takes an inhibition back
    pub fn remove(&mut self, cookie: u32, owner: &str) {
        if self.programs.get(&cookie).is_some_and(|o| o == owner) {
            self.programs.remove(&cookie);
        }
    }
    /// true = it held something
    pub fn gone(&mut self, owner: &str) -> bool {
        let before = self.programs.len();
        self.programs.retain(|_, o| o != owner);
        self.programs.len() != before
    }
    /// the strongest thing held
    pub fn held(&self) -> Option<Awake> {
        let programs = (!self.programs.is_empty()).then_some(Awake::Sleep);
        self.shell.values().copied().chain(programs).chain(self.stay).max()
    }
}

pub type Shared = Arc<Mutex<Holders>>;
pub type Changed = Arc<dyn Fn() + Send + Sync>;

struct Inhibit(Shared, Changed);

#[zbus::interface(name = "org.freedesktop.PowerManagement.Inhibit")]
impl Inhibit {
    fn inhibit(&self, _application: &str, _reason: &str, #[zbus(header)] h: zbus::message::Header<'_>) -> u32 {
        let cookie = self.0.lock().unwrap().add(h.sender().map(|s| s.as_str()).unwrap_or_default());
        (self.1)();
        cookie
    }
    fn un_inhibit(&self, cookie: u32, #[zbus(header)] h: zbus::message::Header<'_>) {
        self.0.lock().unwrap().remove(cookie, h.sender().map(|s| s.as_str()).unwrap_or_default());
        (self.1)();
    }
    fn has_inhibit(&self) -> bool {
        self.0.lock().unwrap().held().is_some()
    }
}

/// Serve the name until the bus goes. Fails when another program has it (a Plasma session).
pub async fn serve(holders: Shared, changed: Changed) -> zbus::Result<()> {
    let bus = zbus::connection::Builder::session()?
        .serve_at("/org/freedesktop/PowerManagement/Inhibit", Inhibit(holders.clone(), changed.clone()))?
        .name("org.freedesktop.PowerManagement.Inhibit")?
        .build()
        .await?;
    // a program that dies never calls UnInhibit
    let mut owners = zbus::fdo::DBusProxy::new(&bus).await?.receive_name_owner_changed().await?;
    while let Some(s) = owners.next().await {
        let Ok(a) = s.args() else { continue };
        // every program that quits comes by here
        if a.new_owner().is_none() && holders.lock().unwrap().gone(a.name().as_str()) {
            changed();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_switch_outlives_its_connection() {
        let mut h = Holders { stay: Some(Awake::Screen), ..Default::default() };
        h.set(1, Some(Awake::Sleep));
        h.set(1, None);
        assert_eq!(h.held(), Some(Awake::Screen));
        h.stay = None;
        assert_eq!(h.held(), None);
    }

    #[test]
    fn the_strongest_holder_wins_and_each_ends_its_own() {
        let mut h = Holders::default();
        assert_eq!(h.held(), None);
        let c = h.add(":1.5");
        assert_eq!(h.held(), Some(Awake::Sleep));
        h.set(7, Some(Awake::Screen));
        assert_eq!(h.held(), Some(Awake::Screen));
        h.set(7, None);
        h.remove(c, ":1.6");
        assert_eq!(h.held(), Some(Awake::Sleep));
        assert!(!h.gone(":1.6"));
        assert!(h.gone(":1.5"));
        assert_eq!(h.held(), None);
    }
}
