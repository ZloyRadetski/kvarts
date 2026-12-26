//! UDisks2 removable & internal drive discovery, mount, unmount, and eject over system D-Bus.
use std::collections::HashMap;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const DEST: &str = "org.freedesktop.UDisks2";
const ROOT_PATH: &str = "/org/freedesktop/UDisks2";

#[derive(Debug, Clone)]
pub struct UDiskDevice {
    pub object_path: String,
    pub label: String,
    pub mount_point: String,
    pub mounted: bool,
    pub removable: bool,
}

type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

fn str_prop(map: &HashMap<String, OwnedValue>, key: &str) -> String {
    map.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .map(str::to_string)
        .unwrap_or_default()
}

fn bool_prop(map: &HashMap<String, OwnedValue>, key: &str) -> bool {
    map.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
}

fn u64_prop(map: &HashMap<String, OwnedValue>, key: &str) -> u64 {
    map.get(key).and_then(|v| u64::try_from(v).ok()).unwrap_or(0)
}

fn obj_prop(map: &HashMap<String, OwnedValue>, key: &str) -> String {
    map.get(key)
        .and_then(|v| <&zbus::zvariant::ObjectPath<'_>>::try_from(v).ok())
        .map(|o| o.as_str().to_string())
        .unwrap_or_default()
}

fn mount_points(map: &HashMap<String, OwnedValue>) -> Vec<String> {
    let Some(val) = map.get("MountPoints") else { return Vec::new() };
    let Ok(arr) = Vec::<Vec<u8>>::try_from(val.clone()) else { return Vec::new() };
    arr.into_iter()
        .filter_map(|mut bytes| {
            while bytes.last() == Some(&0) {
                bytes.pop();
            }
            String::from_utf8(bytes).ok()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn format_gb(bytes: u64) -> String {
    if bytes >= 1_000_000_000_000 {
        format!("{:.1} TB", bytes as f64 / 1e12)
    } else if bytes >= 1_000_000_000 {
        format!("{:.0} GB", bytes as f64 / 1e9)
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1e6)
    } else {
        String::new()
    }
}

/// Enumerate user-facing filesystems from UDisks2 (both mounted and unmounted).
pub fn list_devices() -> Vec<UDiskDevice> {
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return Vec::new() };
    handle.block_on(list_devices_async())
}

async fn list_devices_async() -> Vec<UDiskDevice> {
    let Ok(conn) = zbus::Connection::system().await else { return Vec::new() };
    let Ok(reply) = conn
        .call_method(Some(DEST), ROOT_PATH, Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())
        .await
    else {
        return Vec::new();
    };
    let Ok(objects) = reply.body().deserialize::<ManagedObjects>() else { return Vec::new() };

    let mut drive_removable: HashMap<String, bool> = HashMap::new();
    let mut drive_model: HashMap<String, String> = HashMap::new();
    for (path, ifaces) in &objects {
        if let Some(drive) = ifaces.get("org.freedesktop.UDisks2.Drive") {
            let rem = bool_prop(drive, "Removable") || bool_prop(drive, "MediaRemovable") || bool_prop(drive, "Ejectable");
            drive_removable.insert(path.as_str().to_string(), rem);
            let model = str_prop(drive, "Model");
            if !model.is_empty() {
                drive_model.insert(path.as_str().to_string(), model);
            }
        }
    }

    let mut out = Vec::new();
    for (path, ifaces) in &objects {
        let Some(fs_iface) = ifaces.get("org.freedesktop.UDisks2.Filesystem") else { continue };
        let Some(blk) = ifaces.get("org.freedesktop.UDisks2.Block") else { continue };
        if bool_prop(blk, "HintIgnore") {
            continue;
        }
        let usage = str_prop(blk, "IdUsage");
        if usage != "filesystem" {
            continue;
        }
        let mps = mount_points(fs_iface);
        // Skip system root / boot / efi partitions
        if mps.iter().any(|m| m == "/" || m.starts_with("/boot") || m == "/home") {
            continue;
        }
        let drive_path = obj_prop(blk, "Drive");
        let removable = drive_removable.get(&drive_path).copied().unwrap_or(false);
        let hint_system = bool_prop(blk, "HintSystem");
        // Show removable drives always, plus non-system partitions (e.g. external/data drives)
        if !removable && hint_system && mps.is_empty() {
            continue;
        }
        let size = u64_prop(blk, "Size");
        let id_label = str_prop(blk, "IdLabel");
        let hint_name = str_prop(blk, "HintName");
        let label = if !hint_name.is_empty() {
            hint_name
        } else if !id_label.is_empty() {
            id_label
        } else if let Some(m) = mps.first() {
            std::path::Path::new(m).file_name().and_then(|n| n.to_str()).unwrap_or(m).to_string()
        } else if let Some(model) = drive_model.get(&drive_path) {
            let sz = format_gb(size);
            if sz.is_empty() { model.clone() } else { format!("{model} ({sz})") }
        } else {
            let sz = format_gb(size);
            if sz.is_empty() { "Volume".into() } else { format!("Volume ({sz})") }
        };

        out.push(UDiskDevice {
            object_path: path.as_str().to_string(),
            label,
            mount_point: mps.first().cloned().unwrap_or_default(),
            mounted: !mps.is_empty(),
            removable,
        });
    }

    out.sort_by(|a, b| b.removable.cmp(&a.removable).then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase())));
    out
}

/// Mount a UDisks2 block object path; returns the resulting mount point path.
pub fn mount(device: &str) -> Result<String, String> {
    let handle = tokio::runtime::Handle::try_current().map_err(|e| e.to_string())?;
    handle.block_on(mount_async(device))
}

async fn mount_async(device: &str) -> Result<String, String> {
    if !device.starts_with("/org/freedesktop/UDisks2/block_devices/") {
        return Err("Invalid device path".into());
    }
    let conn = zbus::Connection::system().await.map_err(|e| e.to_string())?;
    let opts: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = conn
        .call_method(Some(DEST), device, Some("org.freedesktop.UDisks2.Filesystem"), "Mount", &(opts,))
        .await
        .map_err(|e| e.to_string())?;
    let mp: String = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(mp)
}

/// Unmount (and optionally eject) a UDisks2 block object path.
pub fn unmount(device: &str, eject: bool) -> Result<(), String> {
    let handle = tokio::runtime::Handle::try_current().map_err(|e| e.to_string())?;
    handle.block_on(unmount_async(device, eject))
}

async fn unmount_async(device: &str, eject: bool) -> Result<(), String> {
    if !device.starts_with("/org/freedesktop/UDisks2/block_devices/") {
        return Err("Invalid device path".into());
    }
    let conn = zbus::Connection::system().await.map_err(|e| e.to_string())?;
    // Guard against unmounting critical system mounts
    if let Ok(reply) = conn
        .call_method(Some(DEST), device, Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.UDisks2.Filesystem", "MountPoints"))
        .await
        && let Ok(val) = reply.body().deserialize::<OwnedValue>()
        && let Ok(arr) = Vec::<Vec<u8>>::try_from(val)
    {
        for mut bytes in arr {
            while bytes.last() == Some(&0) {
                bytes.pop();
            }
            if let Ok(mp) = String::from_utf8(bytes)
                && (mp == "/" || mp == "/home" || mp == "/usr" || mp == "/var" || mp.starts_with("/boot"))
            {
                return Err(kvarts_config::i18n::tr("System folder or partition is protected"));
            }
        }
    }
    let opts: HashMap<&str, Value<'_>> = HashMap::new();
    conn.call_method(Some(DEST), device, Some("org.freedesktop.UDisks2.Filesystem"), "Unmount", &(opts,))
        .await
        .map_err(|e| e.to_string())?;
    if eject
        && let Ok(reply) = conn
            .call_method(
                Some(DEST),
                device,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &("org.freedesktop.UDisks2.Block", "Drive"),
            )
            .await
        && let Ok(val) = reply.body().deserialize::<OwnedValue>()
        && let Ok(drive) = <&zbus::zvariant::ObjectPath<'_>>::try_from(&val)
        && drive.as_str() != "/"
    {
        let eject_opts: HashMap<&str, Value<'_>> = HashMap::new();
        let _ = conn.call_method(Some(DEST), drive.as_str(), Some("org.freedesktop.UDisks2.Drive"), "Eject", &(eject_opts,)).await;
    }
    Ok(())
}
