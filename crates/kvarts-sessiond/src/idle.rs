//! What happens when nobody is at the computer: the screen goes off, later it sleeps. KWin tells when the input
//! has been idle (`ext-idle-notify-v1`, which already keeps quiet while a program holds a Wayland idle inhibitor,
//! as video players do), so nothing here polls. Settings `power.*`, with `power.battery.*` on battery.
//! The lock after a while is not here: KWin's own screen locker does it (scripts/kvarts-lockopt).

use kvarts_proto::Awake;
use std::{path::Path, time::Duration};
use tokio::sync::mpsc::UnboundedSender;
use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry, wl_seat},
    delegate_noop, Connection, Dispatch, QueueHandle,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Dim,
    ScreenOff,
    Lock,
    Suspend,
}

/// one thing to do after `minutes` without input, on mains or on battery
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub stage: Stage,
    pub battery: bool,
    pub minutes: u32,
}

/// the rules of the settings; 0 minutes = never. `has_battery` = false leaves the battery ones out
pub fn rules(values: &serde_json::Value, has_battery: bool) -> Vec<Rule> {
    let power = &values["power"];
    let mut out = vec![];
    for (battery, t) in [(false, power), (true, &power["battery"])] {
        if battery && !has_battery {
            continue;
        }
        let stages: &[(Stage, &str)] = if battery {
            &[(Stage::Dim, "dim_min"), (Stage::ScreenOff, "screen_off_min"), (Stage::Lock, "lock_min"), (Stage::Suspend, "suspend_min")]
        } else {
            &[(Stage::Dim, "dim_min"), (Stage::ScreenOff, "screen_off_min"), (Stage::Suspend, "suspend_min")]
        };
        for &(stage, key) in stages {
            let minutes = t[key].as_f64().unwrap_or(0.0).clamp(0.0, 24.0 * 60.0) as u32;
            if minutes > 0 {
                out.push(Rule { stage, battery, minutes });
            }
        }
    }
    out
}

/// is this rule to be carried out now? Not on the other power source, not while something holds it back
pub fn applies(rule: Rule, on_battery: bool, held: Option<Awake>) -> bool {
    let free = match rule.stage {
        Stage::Dim | Stage::ScreenOff | Stage::Lock => held != Some(Awake::Screen),
        Stage::Suspend => held.is_none(),
    };
    rule.battery == on_battery && free
}

fn supplies(dir: &Path) -> impl Iterator<Item = (String, std::path::PathBuf)> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| {
        let p = e.path();
        (std::fs::read_to_string(p.join("type")).unwrap_or_default().trim().to_string(), p)
    })
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// (the machine has a battery of its own, it runs from it now). A mouse's battery (`scope` = Device) does not count
pub fn battery(dir: &Path) -> (bool, bool) {
    let all: Vec<_> = supplies(dir).collect();
    let has = all.iter().any(|(t, p)| t == "Battery" && read(&p.join("scope")) != "Device");
    let mains = all.iter().any(|(t, p)| t != "Battery" && read(&p.join("online")) == "1");
    (has, has && !mains)
}

struct State(UnboundedSender<Event>);

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Idle(Rule),
    Resumed(Rule),
}

impl Dispatch<ExtIdleNotificationV1, Rule> for State {
    fn event(s: &mut Self, _: &ExtIdleNotificationV1, e: ext_idle_notification_v1::Event, rule: &Rule, _: &Connection, _: &QueueHandle<Self>) {
        let _ = s.0.send(match e {
            ext_idle_notification_v1::Event::Idled => Event::Idle(*rule),
            ext_idle_notification_v1::Event::Resumed => Event::Resumed(*rule),
            _ => return,
        });
    }
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ExtIdleNotifierV1);

/// The connection to KWin; requests are made from the service's tasks, events are read on a thread of its own.
pub struct Idle {
    conn: Connection,
    qh: QueueHandle<State>,
    notifier: ExtIdleNotifierV1,
    seat: wl_seat::WlSeat,
    armed: Vec<ExtIdleNotificationV1>,
}

impl Idle {
    /// `None` without a compositor that can tell; the rest of the service works without it
    pub fn connect(events: UnboundedSender<Event>) -> Option<Idle> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let notifier: ExtIdleNotifierV1 = globals.bind(&qh, 1..=1, ()).ok()?;
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
        std::thread::spawn(move || {
            let mut state = State(events);
            while queue.blocking_dispatch(&mut state).is_ok() {}
            // KWin is gone: systemd starts the service again with the next one
            std::process::exit(1);
        });
        Some(Idle { conn, qh, notifier, seat, armed: vec![] })
    }

    /// Replace every timer: each counts from now, so this is also how a held back one is tried again
    pub fn arm(&mut self, rules: &[Rule]) {
        self.armed.drain(..).for_each(|n| n.destroy());
        for r in rules {
            let ms = Duration::from_secs(u64::from(r.minutes) * 60).as_millis() as u32;
            self.armed.push(self.notifier.get_idle_notification(ms, &self.seat, &self.qh, *r));
        }
        let _ = self.conn.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rule(stage: Stage, battery: bool) -> Rule {
        Rule { stage, battery, minutes: 1 }
    }

    #[test]
    fn zero_means_never_and_battery_rules_need_a_battery() {
        let v = json!({ "power": { "screen_off_min": 10, "suspend_min": 0, "battery": { "screen_off_min": 3, "suspend_min": 15 } } });
        assert_eq!(rules(&v, false), [Rule { stage: Stage::ScreenOff, battery: false, minutes: 10 }]);
        assert_eq!(rules(&v, true).len(), 3);
        assert!(rules(&json!({}), true).is_empty());
    }

    #[test]
    fn keeping_awake_holds_back_what_it_says() {
        assert!(applies(rule(Stage::ScreenOff, false), false, Some(Awake::Sleep)));
        assert!(!applies(rule(Stage::Suspend, false), false, Some(Awake::Sleep)));
        assert!(!applies(rule(Stage::ScreenOff, false), false, Some(Awake::Screen)));
        assert!(!applies(rule(Stage::Suspend, false), false, Some(Awake::Screen)));
        assert!(!applies(rule(Stage::Suspend, true), false, None));
        assert!(applies(rule(Stage::Suspend, true), true, None));
    }

    #[test]
    fn a_mouse_battery_does_not_make_a_laptop() {
        let dir = std::env::temp_dir().join(format!("kvarts-power-{}", std::process::id()));
        let put = |n: &str, f: &str, v: &str| {
            std::fs::create_dir_all(dir.join(n)).unwrap();
            std::fs::write(dir.join(n).join(f), v).unwrap();
        };
        put("mouse", "type", "Battery");
        put("mouse", "scope", "Device");
        assert_eq!(battery(&dir), (false, false));
        put("BAT0", "type", "Battery");
        put("AC", "type", "Mains");
        put("AC", "online", "1");
        assert_eq!(battery(&dir), (true, false));
        put("AC", "online", "0");
        assert_eq!(battery(&dir), (true, true));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
