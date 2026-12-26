//! The keyboard while a password is asked for: the English layout, no Caps Lock. The KWin plugin `kwin/password` does it
//! and puts everything back when we let go (or die). It is told from here and not by the window, so it works with any
//! `polkit` package.
use crate::Core;
use tokio::sync::broadcast::error::RecvError;

async fn hold(conn: &zbus::Connection, on: bool) {
    // no plugin (it did not build, another compositor): the keyboard stays as it is
    let _ = conn.call_method(Some("org.kde.KWin"), "/org/kvarts/PasswordKeyboard", Some("org.kvarts.PasswordKeyboard"), "Hold", &on).await;
}

pub async fn follow(core: &Core) {
    let mut events = core.events.subscribe();
    let conn = match zbus::Connection::session().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kvarts-authd: no session bus, the layout is not switched for passwords: {e}");
            return;
        }
    };
    let mut held = false;
    loop {
        // the state now, not the one in the event: several may have gone by
        let on = core.asking();
        if on != held {
            held = on;
            hold(&conn, on).await;
        }
        if let Err(RecvError::Closed) = events.recv().await {
            return;
        }
    }
}
