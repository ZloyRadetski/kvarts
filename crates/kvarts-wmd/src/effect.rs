//! A KWin effect of ours that is loaded only while it has something to do (`snow`, `glass`); it is never enabled in
//! kwinrc.

use crate::EffectsProxy;
use std::time::Duration;

/// KWin may still be starting. After this many seconds only its script (`kwin_is_back`) or a change starts another try
pub const TRIES: u32 = 30;

/// what is asked of KWin; a trait so the order of things can be tested without it
pub trait Kwin {
    /// `None`: KWin does not answer
    async fn loaded(&self) -> Option<bool>;
    async fn load(&self) -> bool;
    async fn reconfigure(&self);
    async fn unload(&self);
}

/// the effect of this name in the running KWin
pub struct Bus(pub zbus::Connection, pub &'static str);

impl Bus {
    /// KWin that hangs must not hang us
    async fn ask<T>(&self, call: impl AsyncFnOnce(&EffectsProxy<'_>) -> zbus::Result<T>) -> Option<T> {
        let go = async { call(&EffectsProxy::new(&self.0).await?).await };
        tokio::time::timeout(Duration::from_secs(5), go).await.ok()?.ok()
    }
}

impl Kwin for Bus {
    async fn loaded(&self) -> Option<bool> { self.ask(async |fx| fx.is_effect_loaded(self.1).await).await }
    async fn load(&self) -> bool { self.ask(async |fx| fx.load_effect(self.1).await).await.unwrap_or(false) }
    async fn reconfigure(&self) { self.ask(async |fx| fx.reconfigure_effect(self.1).await).await; }
    async fn unload(&self) { self.ask(async |fx| fx.unload_effect(self.1).await).await; }
}

#[cfg(test)]
pub mod mock {
    use super::Kwin;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    pub struct Fake { pub loaded: bool, pub silent: u32, pub missing: bool, pub log: Vec<&'static str> }

    #[derive(Clone, Default)]
    pub struct Mock(pub Rc<RefCell<Fake>>);

    impl Mock {
        pub fn log(&self) -> Vec<&'static str> { std::mem::take(&mut self.0.borrow_mut().log) }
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
}
