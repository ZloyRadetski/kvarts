//! Settings of one mouse or touchpad, read from and written to KWin. KWin keeps them per device in
//! `kcminputrc` itself, so Kvarts stores no copy.
//!
//! A manifest field with `live = "<prop>"` is such a setting; `live = "device"` picks the device.
use serde_json::{json, Map, Value as Json};
use std::process::Command;

const INTERFACE: &str = "org.kde.KWin.InputDevice";

#[derive(Debug, Clone)]
struct Node {
    path: String,
    props: Map<String, Json>,
}

impl Node {
    fn flag(&self, p: &str) -> bool {
        self.props.get(p).and_then(Json::as_bool) == Some(true)
    }
    fn number(&self, p: &str) -> f64 {
        self.props.get(p).and_then(Json::as_f64).unwrap_or(0.0)
    }
    fn text(&self, p: &str) -> &str {
        self.props.get(p).and_then(Json::as_str).unwrap_or("")
    }

    /// a mouse or touchpad: KWin also calls headsets, "consumer control" keys and ydotool pointers
    fn is_pointing_device(&self) -> bool {
        self.flag("pointer")
            && !self.flag("isVirtual")
            && !self.flag("alphaNumericKeyboard")
            && !self.flag("touch")
            && !self.flag("tabletTool")
            && (self.flag("touchpad") || self.number("supportedButtons") != 0.0)
    }

    fn supports(&self, prop: &str) -> bool {
        match prop {
            "enabled" => self.flag("supportsDisableEvents"),
            "pointerAcceleration" => self.flag("supportsPointerAcceleration"),
            "accelProfile" => self.flag("supportsPointerAccelerationProfileFlat") && self.flag("supportsPointerAccelerationProfileAdaptive"),
            "leftHanded" => self.flag("supportsLeftHanded"),
            "middleEmulation" => self.flag("supportsMiddleEmulation"),
            "naturalScroll" => self.flag("supportsNaturalScroll"),
            "scrollFactor" => self.props.contains_key("scrollFactor"),
            "scrollMethod" => self.flag("supportsScrollTwoFinger") && self.flag("supportsScrollEdge"),
            "scrollOnButtonDown" => self.flag("supportsScrollOnButtonDown"),
            "tapToClick" | "tapAndDrag" | "tapDragLock" => self.number("tapFingerCount") > 0.0,
            "disableWhileTyping" => self.flag("supportsDisableWhileTyping"),
            "disableEventsOnExternalMouse" => self.flag("supportsDisableEventsOnExternalMouse"),
            "clickMethod" => self.flag("supportsClickMethodAreas") && self.flag("supportsClickMethodClickfinger"),
            "lmrTapButtonMap" => self.flag("supportsLmrTapButtonMap"),
            _ => false,
        }
    }
}

/// one physical device; it may consist of several of KWin's event nodes, which are set together
#[derive(Debug, Clone)]
pub struct Mouse {
    pub id: String,
    pub name: String,
    /// the node whose values are shown comes first
    nodes: Vec<Node>,
}

impl Mouse {
    fn node(&self, prop: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.supports(prop))
    }

    pub fn supports(&self, prop: &str) -> bool {
        self.node(prop).is_some()
    }

    pub fn get(&self, prop: &str) -> Option<Json> {
        let n = self.node(prop)?;
        match prop {
            "accelProfile" => Some(json!(if n.flag("pointerAccelerationProfileFlat") { "flat" } else { "adaptive" })),
            "clickMethod" => Some(json!(if n.flag("clickMethodClickfinger") { "clickfinger" } else { "areas" })),
            "scrollMethod" => Some(json!(if n.flag("scrollTwoFinger") { "two_finger" } else if n.flag("scrollEdge") { "edge" } else { "none" })),
            "pointerAcceleration" | "scrollFactor" => Some(json!(n.number(prop))),
            _ => Some(json!(n.flag(prop))),
        }
    }

    /// what is used when the user has not chosen: KWin's own, but tapping is off (see `kvarts-configd`)
    pub fn default_of(&self, prop: &str) -> Option<Json> {
        let n = self.node(prop)?;
        Some(match prop {
            "enabled" => json!(true),
            "pointerAcceleration" => json!(n.number("defaultPointerAcceleration")),
            "accelProfile" => json!(if n.flag("defaultPointerAccelerationProfileFlat") { "flat" } else { "adaptive" }),
            "clickMethod" => json!(if n.flag("defaultClickMethodClickfinger") { "clickfinger" } else { "areas" }),
            "scrollMethod" => json!(if n.flag("scrollTwoFingerEnabledByDefault") { "two_finger" } else if n.flag("scrollEdgeEnabledByDefault") { "edge" } else { "none" }),
            "scrollFactor" => json!(1.0),
            "leftHanded" => json!(n.flag("leftHandedEnabledByDefault")),
            "middleEmulation" => json!(n.flag("middleEmulationEnabledByDefault")),
            "naturalScroll" => json!(n.flag("naturalScrollEnabledByDefault")),
            "scrollOnButtonDown" => json!(n.flag("scrollOnButtonDownEnabledByDefault")),
            "tapToClick" => json!(false),
            "tapAndDrag" => json!(n.flag("tapAndDragEnabledByDefault")),
            "tapDragLock" => json!(n.flag("tapDragLockEnabledByDefault")),
            "disableWhileTyping" => json!(n.flag("disableWhileTypingEnabledByDefault")),
            "disableEventsOnExternalMouse" => json!(n.flag("disableEventsOnExternalMouseEnabledByDefault")),
            "lmrTapButtonMap" => json!(n.flag("lmrTapButtonMapEnabledByDefault")),
            _ => return None,
        })
    }

    /// set on every node of the device that has the setting; false = not every one took it
    pub fn set(&mut self, prop: &str, value: &Json) -> bool {
        let Some((name, signature, arg)) = write_of(prop, value) else { return false };
        let mut ok = self.supports(prop);
        for n in self.nodes.iter_mut().filter(|n| n.supports(prop)) {
            if crate::apply::disabled() {
                eprintln!("kvarts-config: not applied (KVARTS_NO_APPLY): {} {name} {arg}", n.path);
            } else if prop == "scrollMethod" && value.as_str() == Some("none") {
                for key in ["scrollTwoFinger", "scrollEdge"] {
                    if busctl(&["set-property", "org.kde.KWin", &n.path, INTERFACE, key, "b", "false"]).is_none() {
                        ok = false;
                    }
                }
            } else if busctl(&["set-property", "org.kde.KWin", &n.path, INTERFACE, name, signature, &arg]).is_none() {
                eprintln!("kvarts-config: KWin refused {name} {arg} for {}", n.path);
                ok = false;
                continue;
            }
            match prop {
                "accelProfile" => {
                    n.props.insert("pointerAccelerationProfileFlat".into(), json!(name == "pointerAccelerationProfileFlat"));
                }
                "clickMethod" => {
                    n.props.insert("clickMethodClickfinger".into(), json!(name == "clickMethodClickfinger"));
                    n.props.insert("clickMethodAreas".into(), json!(name == "clickMethodAreas"));
                }
                "scrollMethod" => {
                    n.props.insert("scrollTwoFinger".into(), json!(value.as_str() == Some("two_finger")));
                    n.props.insert("scrollEdge".into(), json!(value.as_str() == Some("edge")));
                }
                _ => {
                    n.props.insert(prop.into(), value.clone());
                }
            }
        }
        ok
    }
}

/// the D-Bus property, its signature and the argument that set `prop` to `value`
fn write_of(prop: &str, value: &Json) -> Option<(&'static str, &'static str, String)> {
    let name = match prop {
        // the two profiles are one switch: turning one on turns the other off
        "accelProfile" => {
            let name = match value.as_str()? {
                "flat" => "pointerAccelerationProfileFlat",
                "adaptive" => "pointerAccelerationProfileAdaptive",
                _ => return None,
            };
            return Some((name, "b", "true".into()));
        }
        "clickMethod" => {
            let name = match value.as_str()? {
                "clickfinger" => "clickMethodClickfinger",
                "areas" => "clickMethodAreas",
                _ => return None,
            };
            return Some((name, "b", "true".into()));
        }
        "scrollMethod" => {
            let (name, arg) = match value.as_str()? {
                "two_finger" => ("scrollTwoFinger", "true"),
                "edge" => ("scrollEdge", "true"),
                "none" => ("scrollTwoFinger", "false"),
                _ => return None,
            };
            return Some((name, "b", arg.into()));
        }
        "pointerAcceleration" => return Some(("pointerAcceleration", "d", value.as_f64()?.clamp(-1.0, 1.0).to_string())),
        "scrollFactor" => return Some(("scrollFactor", "d", value.as_f64()?.max(0.1).to_string())),
        "enabled" => "enabled",
        "leftHanded" => "leftHanded",
        "middleEmulation" => "middleEmulation",
        "naturalScroll" => "naturalScroll",
        "scrollOnButtonDown" => "scrollOnButtonDown",
        "tapToClick" => "tapToClick",
        "tapAndDrag" => "tapAndDrag",
        "tapDragLock" => "tapDragLock",
        "disableWhileTyping" => "disableWhileTyping",
        "disableEventsOnExternalMouse" => "disableEventsOnExternalMouse",
        "lmrTapButtonMap" => "lmrTapButtonMap",
        _ => return None,
    };
    Some((name, "b", value.as_bool()?.to_string()))
}

fn busctl(args: &[&str]) -> Option<String> {
    // `--`: a negative value is not an option
    let o = Command::new("timeout").args(["5", "busctl", "--user", "--json=short", "--"]).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}

/// the values of a `GetAll` reply: `{"data":[{"name":{"type":"s","data":"…"}, …}]}`
fn props_of(reply: &str) -> Option<Map<String, Json>> {
    let j: Json = serde_json::from_str(reply).ok()?;
    Some(j["data"][0].as_object()?.iter().map(|(k, v)| (k.clone(), v["data"].clone())).collect())
}

fn group(nodes: Vec<Node>) -> Vec<Mouse> {
    let mut groups: Vec<(String, Vec<Node>)> = vec![];
    for n in nodes.into_iter().filter(Node::is_pointing_device) {
        let id = format!("{}{}", n.text("deviceGroupId"), if n.flag("touchpad") { " touchpad" } else { "" });
        match groups.iter_mut().find(|g| g.0 == id) {
            Some(g) => g.1.push(n),
            None => groups.push((id, vec![n])),
        }
    }
    let mut mice: Vec<Mouse> = groups
        .into_iter()
        .map(|(id, mut nodes)| {
            // "Model" before "Model Mouse"
            nodes.sort_by_key(|n| (n.text("name").len(), n.path.clone()));
            let name = nodes[0].text("name").trim_end_matches(" Mouse").to_string();
            Mouse { id, name, nodes }
        })
        .collect();
    mice.sort_by_key(|m| (m.name.to_lowercase(), m.id.clone()));
    mice
}

/// the mouse with this node comes first: a keyboard or an idle receiver may call itself a mouse too, and whoever
/// opens the settings means the mouse in their hand
fn used_first(mice: &mut [Mouse], node: &str) {
    mice.sort_by_key(|m| !m.nodes.iter().any(|n| n.path.rsplit('/').next() == Some(node)));
}

/// the node clicked with last, "event12" (written by the KWin effect kwin/mouse)
fn used() -> Option<String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(std::fs::read_to_string(std::path::Path::new(&dir).join("kvarts/mouse-used")).ok()?.trim().to_string())
}

/// the mice and touchpads KWin has now, the one in use first
pub fn list() -> Vec<Mouse> {
    let manager = busctl(&["get-property", "org.kde.KWin", "/org/kde/KWin/InputDevice", "org.kde.KWin.InputDeviceManager", "devicesSysNames"]);
    let names: Vec<String> = manager
        .and_then(|r| serde_json::from_str::<Json>(&r).ok())
        .and_then(|j| serde_json::from_value(j["data"].clone()).ok())
        .unwrap_or_default();
    let mut mice = group(names
        .into_iter()
        .filter_map(|dev| {
            let path = format!("/org/kde/KWin/InputDevice/{dev}");
            let reply = busctl(&["call", "org.kde.KWin", &path, "org.freedesktop.DBus.Properties", "GetAll", "s", INTERFACE])?;
            Some(Node { props: props_of(&reply)?, path })
        })
        .collect());
    if let Some(node) = used() {
        used_first(&mut mice, &node);
    }
    mice
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(path: &str, props: Json) -> Node {
        Node { path: path.into(), props: props.as_object().unwrap().clone() }
    }

    fn mouse(path: &str, name: &str, group: &str) -> Node {
        node(path, json!({ "name": name, "deviceGroupId": group, "pointer": true, "supportedButtons": 31, "supportsLeftHanded": true }))
    }

    #[test]
    fn only_real_mice_are_listed_and_their_nodes_grouped() {
        let found = group(vec![
            node("headset", json!({ "name": "Headset", "deviceGroupId": "h", "pointer": true, "supportedButtons": 0 })),
            node("tool", json!({ "name": "ydotoold", "deviceGroupId": "y", "pointer": true, "supportedButtons": 255, "isVirtual": true })),
            mouse("event11", "Model Mouse", "g"),
            mouse("event12", "Model", "g"),
            mouse("event19", "Other Mouse", "o"),
        ]);
        let names: Vec<&str> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Model", "Other"]);
        assert_eq!(found[0].nodes.iter().map(|n| n.path.as_str()).collect::<Vec<_>>(), ["event12", "event11"]);
    }

    #[test]
    fn the_mouse_in_use_comes_first() {
        let names = |node: &str| {
            let mut m = group(vec![mouse("/d/event2", "Keyboard Mouse", "k"), mouse("/d/event26", "Real Mouse", "r"), mouse("/d/event27", "Real", "r")]);
            used_first(&mut m, node);
            m.into_iter().map(|m| m.name).collect::<Vec<_>>()
        };
        assert_eq!(names("event26"), ["Real", "Keyboard"]);
        assert_eq!(names("event6"), ["Keyboard", "Real"], "an unplugged one changes nothing");
    }

    #[test]
    fn a_setting_the_device_lacks_has_no_value() {
        let m = &group(vec![mouse("event1", "M", "g")])[0];
        assert_eq!(m.get("leftHanded"), Some(json!(false)));
        assert_eq!(m.get("tapToClick"), None);
        assert_eq!(m.default_of("tapToClick"), None);
    }

    #[test]
    fn writes() {
        assert_eq!(write_of("accelProfile", &json!("flat")), Some(("pointerAccelerationProfileFlat", "b", "true".into())));
        assert_eq!(write_of("pointerAcceleration", &json!(-3)), Some(("pointerAcceleration", "d", "-1".into())));
        assert_eq!(write_of("leftHanded", &json!("yes")), None);
        assert_eq!(write_of("enabled", &json!(false)), Some(("enabled", "b", "false".into())));
        assert_eq!(write_of("clickMethod", &json!("clickfinger")), Some(("clickMethodClickfinger", "b", "true".into())));
        assert_eq!(write_of("scrollMethod", &json!("edge")), Some(("scrollEdge", "b", "true".into())));
        assert_eq!(write_of("disableWhileTyping", &json!(true)), Some(("disableWhileTyping", "b", "true".into())));
    }

    #[test]
    fn a_reply_is_unwrapped() {
        let p = props_of(r#"{"type":"a{sv}","data":[{"name":{"type":"s","data":"M"},"pointer":{"type":"b","data":true}}]}"#).unwrap();
        assert_eq!(Json::Object(p), json!({ "name": "M", "pointer": true }));
    }
}
