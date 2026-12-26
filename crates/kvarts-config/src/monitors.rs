//! Monitors and their stable ids. Per-monitor settings are stored under an id taken from the
//! monitor's EDID (maker + model + serial), so they follow the monitor to another port. A monitor
//! without a readable EDID (virtual outputs, some laptops) is known by its connector: `conn-<name>`.
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// connector name as the compositor and the shell see it: `DP-1`, `HDMI-A-1`, `eDP-1`
    pub connector: String,
    /// stable id used as the file name of its settings
    pub id: String,
    /// "maker model" for people
    pub title: String,
}

/// `/sys/class/drm`, or `$KVARTS_DRM_DIR` (tests)
fn drm_dir() -> PathBuf {
    std::env::var_os("KVARTS_DRM_DIR").map(Into::into).unwrap_or_else(|| "/sys/class/drm".into())
}

/// id of a monitor known only by its connector
pub fn connector_id(connector: &str) -> String {
    format!("conn-{}", sanitize(connector))
}

/// connected monitors, in connector order
pub fn connected() -> Vec<Monitor> {
    let Ok(rd) = std::fs::read_dir(drm_dir()) else { return vec![] };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    dirs.sort();
    let mut out: Vec<Monitor> = vec![];
    for d in dirs {
        // card0-DP-1 → DP-1 (card0 itself and render nodes have no '-')
        let Some(connector) = d.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once('-')).map(|(_, c)| c.to_string()) else {
            continue;
        };
        if std::fs::read_to_string(d.join("status")).map(|s| s.trim() != "connected").unwrap_or(true) {
            continue;
        }
        let edid = std::fs::read(d.join("edid")).unwrap_or_default();
        let m = match Edid::parse(&edid) {
            Some(e) => Monitor { id: e.id(), title: e.title(), connector },
            None => Monitor { id: connector_id(&connector), title: connector.clone(), connector },
        };
        out.push(m);
    }
    // two identical monitors without serial numbers: tell them apart by connector
    let ids: Vec<String> = out.iter().map(|m| m.id.clone()).collect();
    for m in &mut out {
        if ids.iter().filter(|i| **i == m.id).count() > 1 {
            m.id = format!("{}-{}", m.id, sanitize(&m.connector));
        }
    }
    out
}

/// monitor id for a connector: its EDID id if it is connected, else `conn-<connector>`
pub fn id_of(connector: &str, monitors: &[Monitor]) -> String {
    monitors.iter().find(|m| m.connector == connector).map(|m| m.id.clone()).unwrap_or_else(|| connector_id(connector))
}

#[derive(Debug, Clone, PartialEq)]
struct Edid {
    /// three-letter PNP maker code
    pnp: String,
    model: String,
    serial: String,
}

impl Edid {
    fn parse(e: &[u8]) -> Option<Edid> {
        if e.len() < 128 || e[0..8] != [0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0] {
            return None;
        }
        let v = u16::from_be_bytes([e[8], e[9]]);
        let pnp: String = [(v >> 10) & 31, (v >> 5) & 31, v & 31].iter().map(|&c| (b'A' + (c as u8).saturating_sub(1)) as char).collect();
        let product = u16::from_le_bytes([e[10], e[11]]);
        let serial_num = u32::from_le_bytes([e[12], e[13], e[14], e[15]]);
        let (mut model, mut serial) = (String::new(), String::new());
        for off in [54usize, 72, 90, 108] {
            let d = &e[off..off + 18];
            if d[0] == 0 && d[1] == 0 {
                let text: String = d[5..18].iter().take_while(|&&b| b != 0x0A && b != 0).map(|&b| b as char).collect();
                match d[3] {
                    0xFC => model = text.trim().to_string(),
                    0xFF => serial = text.trim().to_string(),
                    _ => {}
                }
            }
        }
        if model.is_empty() {
            model = format!("{product:04x}");
        }
        if serial.is_empty() && serial_num != 0 {
            serial = serial_num.to_string();
        }
        Some(Edid { pnp, model, serial })
    }
    fn id(&self) -> String {
        let mut id = format!("{}-{}", self.pnp, sanitize(&self.model));
        if !self.serial.is_empty() {
            id.push('-');
            id.push_str(&sanitize(&self.serial));
        }
        id
    }
    fn title(&self) -> String {
        format!("{} {}", self.pnp, self.model)
    }
}

/// letters, digits, `-` and `_` only: the id is a file name
fn sanitize(s: &str) -> String {
    s.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a minimal EDID: header, maker "ACI" (ASUS), product, serial, name and serial descriptors
    fn edid(name: &str, serial_text: &str, serial_num: u32) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[0..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
        let code = |c: u8| (c - b'A' + 1) as u16;
        let v = (code(b'A') << 10) | (code(b'C') << 5) | code(b'I');
        e[8..10].copy_from_slice(&v.to_be_bytes());
        e[10..12].copy_from_slice(&0x27a5u16.to_le_bytes());
        e[12..16].copy_from_slice(&serial_num.to_le_bytes());
        let mut desc = |off: usize, tag: u8, text: &str| {
            e[off + 3] = tag;
            let mut t = text.as_bytes().to_vec();
            t.push(0x0A);
            t.resize(13, 0x20);
            e[off + 5..off + 18].copy_from_slice(&t);
        };
        desc(54, 0xFC, name);
        if !serial_text.is_empty() {
            desc(72, 0xFF, serial_text);
        }
        e
    }

    #[test]
    fn edid_ids() {
        let e = Edid::parse(&edid("VG27AQ", "M3LMQS123", 0)).unwrap();
        assert_eq!(e.id(), "ACI-VG27AQ-M3LMQS123");
        assert_eq!(e.title(), "ACI VG27AQ");
        assert_eq!(Edid::parse(&edid("VG27AQ", "", 4242)).unwrap().id(), "ACI-VG27AQ-4242");
        assert_eq!(Edid::parse(&edid("My Screen", "", 0)).unwrap().id(), "ACI-My_Screen");
        assert!(Edid::parse(&[0u8; 128]).is_none());
        assert!(Edid::parse(&[]).is_none());
    }

    #[test]
    fn connected_from_sysfs() {
        let base = std::env::temp_dir().join(format!("kvarts-drm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let add = |name: &str, status: &str, e: &[u8]| {
            let d = base.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("status"), format!("{status}\n")).unwrap();
            std::fs::write(d.join("edid"), e).unwrap();
        };
        add("card1-DP-1", "connected", &edid("VG27AQ", "", 0));
        add("card1-DP-2", "connected", &edid("VG27AQ", "", 0));
        add("card1-HDMI-A-1", "disconnected", &[]);
        add("card1-Virtual-1", "connected", &[]);
        std::fs::create_dir_all(base.join("card1")).unwrap();
        // SAFETY: the only test that sets this variable
        unsafe { std::env::set_var("KVARTS_DRM_DIR", &base) };
        let m = connected();
        unsafe { std::env::remove_var("KVARTS_DRM_DIR") };
        let ids: Vec<(&str, &str)> = m.iter().map(|m| (m.connector.as_str(), m.id.as_str())).collect();
        assert_eq!(ids, vec![("DP-1", "ACI-VG27AQ-DP-1"), ("DP-2", "ACI-VG27AQ-DP-2"), ("Virtual-1", "conn-Virtual-1")]);
        assert_eq!(id_of("DP-2", &m), "ACI-VG27AQ-DP-2");
        assert_eq!(id_of("eDP-1", &m), "conn-eDP-1");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    fn header() -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[0..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
        e
    }
    fn maker(e: &mut [u8], a: u8, b: u8, c: u8) {
        let code = |c: u8| (c - b'A' + 1) as u16;
        e[8..10].copy_from_slice(&((code(a) << 10) | (code(b) << 5) | code(c)).to_be_bytes());
    }
    fn desc(e: &mut [u8], off: usize, tag: u8, text: &[u8]) {
        e[off + 3] = tag;
        let mut t = text.to_vec();
        t.push(0x0A);
        t.resize(13, 0x20);
        e[off + 5..off + 18].copy_from_slice(&t);
    }

    #[test]
    fn sanitize_keeps_letters_digits_and_dash() {
        assert_eq!(sanitize("DP-1"), "DP-1");
        assert_eq!(sanitize("  HDMI-A-1 "), "HDMI-A-1", "trimmed");
        assert_eq!(sanitize("a b/c.d_e"), "a_b_c_d_e");
        assert_eq!(sanitize("../etc"), "___etc", "no path escapes");
        assert_eq!(sanitize(""), "");
        assert_eq!(sanitize("Ünï"), "_n_", "non-ASCII letters are replaced per character");
    }

    #[test]
    fn connector_ids() {
        assert_eq!(connector_id("DP-1"), "conn-DP-1");
        assert_eq!(connector_id("Virtual-1"), "conn-Virtual-1");
        assert_eq!(connector_id("weird name/../x"), "conn-weird_name____x");
        assert_eq!(connector_id(""), "conn-");
    }

    #[test]
    fn id_of_uses_the_edid_id_when_connected() {
        let ms = vec![
            Monitor { connector: "DP-1".into(), id: "ACI-X-1".into(), title: "t".into() },
            Monitor { connector: "HDMI-A-1".into(), id: "DEL-Y".into(), title: "u".into() },
        ];
        assert_eq!(id_of("DP-1", &ms), "ACI-X-1");
        assert_eq!(id_of("HDMI-A-1", &ms), "DEL-Y");
        assert_eq!(id_of("eDP-1", &ms), "conn-eDP-1");
        assert_eq!(id_of("DP-1", &[]), "conn-DP-1");
        assert_eq!(id_of("dp-1", &ms), "conn-dp-1", "connector names are case sensitive");
    }

    #[test]
    fn edid_rejects_short_or_wrong_headers() {
        assert!(Edid::parse(&[]).is_none());
        assert!(Edid::parse(&header()[..127]).is_none());
        let mut bad = header();
        bad[0] = 1;
        assert!(Edid::parse(&bad).is_none());
        let mut bad = header();
        bad[7] = 1;
        assert!(Edid::parse(&bad).is_none());
        assert!(Edid::parse(&[0u8; 128]).is_none());
        assert!(Edid::parse(&header()).is_some());
    }

    #[test]
    fn edid_longer_than_one_block_is_fine() {
        let mut e = header();
        maker(&mut e, b'D', b'E', b'L');
        e.resize(256, 0);
        assert_eq!(Edid::parse(&e).unwrap().pnp, "DEL");
    }

    #[test]
    fn model_falls_back_to_the_product_code() {
        let mut e = header();
        maker(&mut e, b'S', b'A', b'M');
        e[10..12].copy_from_slice(&0x0abcu16.to_le_bytes());
        let p = Edid::parse(&e).unwrap();
        assert_eq!((p.pnp.as_str(), p.model.as_str(), p.serial.as_str()), ("SAM", "0abc", ""));
        assert_eq!(p.id(), "SAM-0abc");
        assert_eq!(p.title(), "SAM 0abc");
    }

    #[test]
    fn serial_comes_from_the_text_descriptor_before_the_number() {
        let mut e = header();
        maker(&mut e, b'L', b'G', b'D');
        e[12..16].copy_from_slice(&4242u32.to_le_bytes());
        assert_eq!(Edid::parse(&e).unwrap().serial, "4242", "the number is the fallback");
        assert_eq!(Edid::parse(&e).unwrap().id(), "LGD-0000-4242");
        desc(&mut e, 90, 0xFF, b"SN-77");
        let p = Edid::parse(&e).unwrap();
        assert_eq!(p.serial, "SN-77");
        assert_eq!(p.id(), "LGD-0000-SN-77");
    }

    #[test]
    fn descriptor_text_stops_at_newline_and_is_trimmed() {
        let mut e = header();
        maker(&mut e, b'A', b'U', b'O');
        desc(&mut e, 54, 0xFC, b"  B156  ");
        let p = Edid::parse(&e).unwrap();
        assert_eq!(p.model, "B156");
        // a full 13 byte name without terminator
        desc(&mut e, 54, 0xFC, b"0123456789ABC");
        e[54 + 5 + 13 - 1] = b'C';
        assert!(Edid::parse(&e).unwrap().model.starts_with("0123456789AB"));
    }

    #[test]
    fn descriptors_that_are_timings_are_ignored() {
        let mut e = header();
        maker(&mut e, b'A', b'B', b'C');
        // a detailed timing has a non-zero pixel clock in the first two bytes
        e[54] = 0x12;
        e[54 + 3] = 0xFC;
        e[54 + 5..54 + 9].copy_from_slice(b"nope");
        assert_eq!(Edid::parse(&e).unwrap().model, "0000");
    }

    #[test]
    fn ids_are_file_name_safe() {
        let mut e = header();
        maker(&mut e, b'A', b'B', b'C');
        desc(&mut e, 54, 0xFC, b"My Mon/itor");
        desc(&mut e, 72, 0xFF, b"../../x");
        let id = Edid::parse(&e).unwrap().id();
        assert_eq!(id, "ABC-My_Mon_itor-______x");
        assert!(!id.contains('/') && !id.contains('.'));
    }

    #[test]
    fn the_same_monitor_on_two_ports_has_the_same_id() {
        let mut e = header();
        maker(&mut e, b'G', b'S', b'M');
        desc(&mut e, 54, 0xFC, b"27GL850");
        desc(&mut e, 72, 0xFF, b"907NTKC");
        assert_eq!(Edid::parse(&e).unwrap().id(), Edid::parse(&e.clone()).unwrap().id());
    }
}
