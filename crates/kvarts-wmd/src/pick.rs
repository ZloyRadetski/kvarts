//! The eyedropper: KWin's own colour picker takes the next click on the screen.
use kvarts_proto::Event;
use serde::Deserialize;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::sync::broadcast;
use zbus::{zvariant::Type, Connection};

/// KWin's reply: a QColor, "(u)" = 0xAARRGGBB
#[derive(Deserialize, Type)]
struct QColor {
    argb: u32,
}

impl QColor {
    fn hex(&self) -> String {
        format!("#{:06x}", self.argb & 0xffffff)
    }
}

static PICKING: AtomicBool = AtomicBool::new(false);

pub fn color(conn: Connection, events: broadcast::Sender<Event>) {
    // one eyedropper at a time: whoever asked second gets the same answer
    if PICKING.swap(true, Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async move {
        let color = tokio::time::timeout(Duration::from_secs(120), ask(&conn)).await.ok().and_then(Result::ok);
        PICKING.store(false, Ordering::SeqCst);
        let _ = events.send(Event::ColorPicked { color });
    });
}

async fn ask(conn: &Connection) -> zbus::Result<String> {
    let reply = conn.call_method(Some("org.kde.KWin"), "/ColorPicker", Some("org.kde.kwin.ColorPicker"), "pick", &()).await?;
    Ok(reply.body().deserialize::<QColor>()?.hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kwins_reply_is_read_as_argb() {
        let m = zbus::message::Message::method_call("/a", "m").unwrap().build(&((0xffe2342au32,),)).unwrap();
        assert_eq!(m.body().signature().to_string(), "(u)");
        assert_eq!(m.body().deserialize::<QColor>().unwrap().hex(), "#e2342a");
    }
}
