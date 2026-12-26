//! The calls of `org.kde.KGlobalAccel` Kvarts needs.

use crate::{Action, OWN};
use anyhow::{Context, Result};
use zbus::blocking::{Connection, Proxy};

/// a key sequence as KGlobalAccel sends it: up to four keys, we only use the first
type Seq = (Vec<i32>,);
type Info = (String, String, String, String, String, String, Vec<i32>, Vec<i32>);

/// an action as the service describes it
pub struct Listed {
    pub action: Action,
    pub component_title: String,
    pub title: String,
    pub keys: Vec<i32>,
}

const SERVICE: &str = "org.kde.kglobalaccel";
// flags of setShortcutKeys
const SET_PRESENT: u32 = 2;
const NO_AUTOLOADING: u32 = 4;

fn seqs(codes: &[i32]) -> Vec<Seq> {
    codes.iter().map(|&c| (vec![c, 0, 0, 0],)).collect()
}

pub struct Accel {
    pub conn: Connection,
}

impl Accel {
    pub fn new() -> Result<Accel> {
        Ok(Accel { conn: Connection::session()? })
    }

    fn root(&self) -> Result<Proxy<'static>> {
        Ok(Proxy::new(&self.conn, SERVICE, "/kglobalaccel", "org.kde.KGlobalAccel")?)
    }

    fn component(&self, unique: &str) -> Result<Proxy<'static>> {
        let path: zbus::zvariant::OwnedObjectPath = self.root()?.call("getComponent", &(unique,))?;
        Ok(Proxy::new(&self.conn, SERVICE, path, "org.kde.kglobalaccel.Component")?)
    }

    /// the bus connection that serves shortcuts now (KWin); changes when KWin restarts
    pub fn owner(&self) -> Option<String> {
        let dbus = zbus::blocking::fdo::DBusProxy::new(&self.conn).ok()?;
        dbus.get_name_owner(SERVICE.try_into().unwrap()).ok().map(|o| o.to_string())
    }

    pub fn running(&self) -> bool {
        self.owner().is_some()
    }

    /// [component, action, component title, action title], which the service wants for most calls
    fn id(&self, a: &Action) -> Vec<String> {
        vec![a.component.clone(), a.name.clone(), String::new(), String::new()]
    }

    fn infos(&self, component: &str) -> Vec<Info> {
        let Ok(c) = self.component(component) else { return vec![] };
        c.call("allShortcutInfos", &()).unwrap_or_default()
    }

    /// every action of every component whose keys can act now: a program that is not running (or
    /// plasmashell outside Plasma) keeps its entries, but nothing happens on its keys
    pub fn all(&self) -> Result<Vec<Listed>> {
        let paths: Vec<zbus::zvariant::OwnedObjectPath> = self.root()?.call("allComponents", &()).context("allComponents")?;
        let mut out = vec![];
        for path in paths {
            let c = Proxy::new(&self.conn, SERVICE, path, "org.kde.kglobalaccel.Component")?;
            if !c.call("isActive", &()).unwrap_or(false) {
                continue;
            }
            let infos: Vec<Info> = c.call("allShortcutInfos", &()).unwrap_or_default();
            out.extend(infos.into_iter().map(|i| Listed {
                action: Action::new(&i.2, &i.0),
                component_title: i.3,
                title: i.1,
                keys: i.6.into_iter().filter(|&k| k != 0).collect(),
            }));
        }
        Ok(out)
    }

    /// the actions a component knows; empty if it does not exist
    pub fn names(&self, component: &str) -> Result<Vec<String>> {
        Ok(self.infos(component).into_iter().map(|i| i.0).collect())
    }

    pub fn exists(&self, a: &Action) -> bool {
        self.infos(&a.component).iter().any(|i| i.0 == a.name)
    }

    pub fn keys(&self, a: &Action) -> Result<Vec<i32>> {
        let keys: Vec<Seq> = self.root()?.call("shortcutKeys", &(self.id(a),)).context("shortcutKeys")?;
        Ok(keys.into_iter().filter_map(|(s,)| s.first().copied()).filter(|&k| k != 0).collect())
    }

    /// set the active keys of any action (what the System Settings page does)
    pub fn set(&self, a: &Action, codes: &[i32]) -> Result<()> {
        let () = if a.component == OWN {
            let _: Vec<Seq> = self.root()?.call("setShortcutKeys", &(self.id(a), seqs(codes), SET_PRESENT | NO_AUTOLOADING)).context("setShortcutKeys")?;
        } else {
            self.root()?.call("setForeignShortcutKeys", &(self.id(a), seqs(codes))).context("setForeignShortcutKeys")?
        };
        Ok(())
    }

    /// who holds this key: (action, "Component: action" for a message)
    pub fn holders_named(&self, code: i32) -> Result<Vec<(Action, String)>> {
        let found: Vec<Info> = self.root()?.call("globalShortcutsByKey", &((vec![code, 0, 0, 0],), (0i32,))).context("globalShortcutsByKey")?;
        Ok(found.into_iter().map(|i| (Action::new(&i.2, &i.0), format!("{}: {}", i.3, i.1))).collect())
    }

    pub fn holders(&self, code: i32) -> Result<Vec<Action>> {
        Ok(self.holders_named(code)?.into_iter().map(|h| h.0).collect())
    }

    /// (re)register one of our own actions
    pub fn register(&self, a: &Action, title: &str) -> Result<()> {
        let id = vec![a.component.clone(), a.name.clone(), "Kvarts".to_string(), title.to_string()];
        let () = self.root()?.call("doRegister", &(id,)).context("doRegister")?;
        Ok(())
    }

    pub fn unregister(&self, a: &Action) -> Result<()> {
        let _: bool = self.root()?.call("unregister", &(&a.component, &a.name)).context("unregister")?;
        Ok(())
    }

    /// while a shortcut is being recorded, no global shortcut may act (KWin would eat the keys)
    pub fn block(&self, on: bool) -> Result<()> {
        let () = self.root()?.call("blockGlobalShortcuts", &(on,))?;
        Ok(())
    }

    /// names of our actions as they are pressed; ends with the connection
    pub fn presses(&self) -> Result<impl Iterator<Item = String>> {
        let p = Proxy::new(&self.conn, SERVICE, format!("/component/{OWN}"), "org.kde.kglobalaccel.Component")?;
        let signals = p.receive_signal("globalShortcutPressed")?;
        Ok(signals.filter_map(|m| m.body().deserialize::<(String, String, i64)>().ok().map(|b| b.1)))
    }
}
