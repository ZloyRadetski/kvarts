//! What each network card is connected to: NetworkManager's answer through `kvarts-netd`, and /sys for a
//! card it has nothing to say about.
use kvarts_proto::{NmEvent, NmLink};
use std::fs;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Nic {
    pub name: String,
    pub wifi: bool,
    pub up: bool,
    pub mac: String,
    /// Mbit/s
    pub speed: Option<u32>,
    /// the active connection on this card
    pub link: Option<NmLink>,
}

pub fn read_all<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Nic> {
    let links = match kvarts_ipc::blocking::snapshot::<NmEvent>("nm", Duration::from_millis(300)) {
        Some(NmEvent::Snapshot { state }) => state.links,
        None => vec![],
    };
    names.map(|n| read(n, &links)).collect()
}

fn read(name: &str, links: &[NmLink]) -> Nic {
    let dir = std::path::Path::new("/sys/class/net").join(name);
    let attr = |a: &str| fs::read_to_string(dir.join(a)).map(|s| s.trim().to_string()).unwrap_or_default();
    let link = links.iter().find(|l| l.device == name && l.kind != "vpn").cloned();
    Nic {
        name: name.to_string(),
        wifi: dir.join("phy80211").exists() || dir.join("wireless").exists(),
        up: matches!(attr("operstate").as_str(), "up" | "unknown"),
        mac: attr("address"),
        speed: link.as_ref().map(|l| l.speed).filter(|s| *s > 0).or_else(|| attr("speed").parse().ok().filter(|s| *s > 0)),
        link,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "reads this machine's network cards and asks the running daemon"]
    fn real_cards() {
        let names: Vec<String> = std::fs::read_dir("/sys/class/net").unwrap().flatten().filter(|e| e.path().join("device").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        println!("{:#?}", super::read_all(names.iter().map(|s| s.as_str())));
    }
}
