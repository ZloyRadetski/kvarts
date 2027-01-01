//! `record.*` of the settings, and what they mean for the encoder and the buffer.
use kvarts_proto::{AudioInput, EngineJob, EngineSink};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Games,
    Always,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub mode: Mode,
    pub secs: u32,
    pub disk: bool,
    /// the ceiling of the buffer in memory, MiB
    pub max_mb: u32,
    pub quality: String,
    /// Mbit/s; 0 = by the quality
    pub bitrate: u32,
    pub fps: u32,
    pub height: u32,
    pub codec: String,
    pub software: bool,
    /// a connector name; "" = where the game or the pointer is
    pub screen: String,
    pub cursor: bool,
    pub system: bool,
    pub mic: bool,
    pub system_volume: f64,
    pub mic_volume: f64,
    pub system_device: String,
    pub mic_device: String,
    pub separate: bool,
    pub folder: String,
    /// replays above this many GB lose the oldest; 0 = never
    pub limit_gb: u32,
    pub notify: bool,
}

impl Settings {
    /// `values`: the nested object of a `config.sock` snapshot
    pub fn read(values: &Value) -> Settings {
        let r = &values["record"];
        let num = |k: &str, d: f64, lo: f64, hi: f64| {
            // a choice may be saved as text
            let v = r[k].as_f64().or_else(|| r[k].as_str().and_then(|s| s.parse().ok()));
            v.filter(|v| v.is_finite()).unwrap_or(d).clamp(lo, hi)
        };
        let int = |k: &str, d: u32, lo: u32, hi: u32| num(k, d as f64, lo as f64, hi as f64).round() as u32;
        let on = |k: &str, d: bool| r[k].as_bool().unwrap_or(d);
        let text = |k: &str, d: &str| r[k].as_str().unwrap_or(d).to_string();
        Settings {
            mode: match r["replay_mode"].as_str() {
                Some("off") => Mode::Off,
                Some("games") => Mode::Games,
                _ => Mode::Always,
            },
            secs: int("replay_secs", 300, 10, 1200),
            disk: r["replay_store"] == "disk",
            max_mb: int("replay_max_mb", 1408, 64, 8192),
            quality: text("quality", "high"),
            bitrate: int("bitrate", 0, 0, 200),
            fps: int("fps", 60, 10, 240),
            height: int("height", 0, 0, 4320),
            codec: text("codec", "h264"),
            software: r["encoder"] == "software",
            screen: text("screen", ""),
            cursor: on("cursor", true),
            system: on("audio_system", true),
            mic: on("audio_mic", false),
            system_volume: num("system_volume", 100.0, 0.0, 200.0) / 100.0,
            mic_volume: num("mic_volume", 100.0, 0.0, 200.0) / 100.0,
            system_device: text("system_device", ""),
            mic_device: text("mic_device", ""),
            separate: on("separate", false),
            folder: text("folder", ""),
            limit_gb: int("limit_gb", 0, 0, 10_000),
            notify: on("notify", true),
        }
    }

    /// what a running engine cannot change: when this differs, the buffer starts anew
    pub fn picture(&self) -> Settings {
        Settings {
            mode: Mode::Off,
            secs: 0,
            max_mb: 0,
            screen: String::new(),
            folder: if self.disk { self.folder.clone() } else { String::new() },
            limit_gb: 0,
            notify: false,
            // the volume and the device of an input that is off change nothing
            system_volume: if self.system { self.system_volume } else { 0.0 },
            mic_volume: if self.mic { self.mic_volume } else { 0.0 },
            system_device: if self.system { self.system_device.clone() } else { String::new() },
            mic_device: if self.mic { self.mic_device.clone() } else { String::new() },
            ..self.clone()
        }
    }

    /// the ceiling of the video bitrate for a picture of this size
    pub fn kbps(&self, w: u32, h: u32) -> u32 {
        if self.bitrate > 0 {
            return self.bitrate * 1000;
        }
        // the size is not known for a window
        let (w, h) = if w == 0 || h == 0 { (2560, 1440) } else { (w, h) };
        let pixels = match self.height {
            0 => w as f64 * h as f64,
            to if to >= h => w as f64 * h as f64,
            to => w as f64 * to as f64 / h as f64 * to as f64,
        };
        let per_pixel = match self.quality.as_str() {
            "low" => 0.06,
            "medium" => 0.10,
            "max" => 0.25,
            _ => 0.15,
        };
        let codec = if self.codec == "h264" { 1.0 } else { 0.65 };
        ((pixels * self.fps as f64 * per_pixel * codec / 1000.0) as u32).max(1000)
    }

    fn cq(&self) -> u32 {
        match self.quality.as_str() {
            "low" => 31,
            "medium" => 27,
            "max" => 19,
            _ => 23,
        }
    }

    fn tracks(&self) -> u32 {
        if self.separate { self.system as u32 + self.mic as u32 } else { (self.system || self.mic) as u32 }
    }

    /// the most the buffer takes, MiB: the length at the full bitrate and a little over, but not above the limit
    pub fn buffer_mb(&self, w: u32, h: u32) -> u32 {
        let kbps = (self.kbps(w, h) + self.tracks() * AUDIO_KBPS) as f64;
        let need = (kbps * 1000.0 / 8.0 * self.secs as f64 * 1.15 / 1_048_576.0).ceil() as u32;
        if self.disk { need.max(16) } else { need.clamp(16, self.max_mb) }
    }

    pub fn job(&self, node: u32, w: u32, h: u32, sink: EngineSink) -> EngineJob {
        let mut audio = vec![];
        if self.system {
            audio.push(AudioInput { playback: true, device: self.system_device.clone(), volume: self.system_volume });
        }
        if self.mic {
            audio.push(AudioInput { playback: false, device: self.mic_device.clone(), volume: self.mic_volume });
        }
        EngineJob {
            node,
            fps: self.fps,
            height: self.height,
            codec: self.codec.clone(),
            software: self.software,
            kbps: self.kbps(w, h),
            cq: self.cq(),
            audio,
            separate: self.separate,
            audio_kbps: AUDIO_KBPS,
            sink,
        }
    }
}

const AUDIO_KBPS: u32 = 160;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_page_and_the_daemon_agree_on_defaults() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../settings");
        let page = kvarts_config::Registry::load_from(&[root.into()]);
        assert!(page.field("record.fps").is_some());
        let of_page = page.fields().filter_map(|f| Some((f.key.strip_prefix("record.")?.to_string(), kvarts_config::Registry::default_of(f)))).collect::<serde_json::Map<_, _>>();
        assert_eq!(Settings::read(&json!({ "record": of_page })), Settings::read(&json!({})));
    }

    #[test]
    fn nonsense_is_bounded() {
        let s = Settings::read(&json!({"record": {"fps": "144", "replay_secs": 1e9, "mic_volume": -5, "replay_max_mb": "x"}}));
        assert_eq!((s.fps, s.secs, s.mic_volume, s.max_mb), (144, 1200, 0.0, 1408));
    }

    #[test]
    fn the_buffer_never_passes_its_limit() {
        let mut s = Settings::read(&json!({}));
        assert_eq!(s.kbps(2560, 1440), 33177);
        // the default length fits the default limit on a 1440p screen
        assert!(s.buffer_mb(2560, 1440) < s.max_mb);
        s.secs = 60;
        let minute = s.buffer_mb(2560, 1440);
        assert!((270..290).contains(&minute), "{minute}");
        s.secs = 1200;
        assert_eq!(s.buffer_mb(2560, 1440), 1408);
        s.disk = true;
        assert!(s.buffer_mb(2560, 1440) > 5000);
        // scaled down to half the height: a quarter of the pixels
        s.height = 720;
        assert_eq!(s.kbps(2560, 1440), 33177 / 4);
    }

    #[test]
    fn what_restarts_the_buffer() {
        let a = Settings::read(&json!({}));
        let same = |v| Settings::read(&v).picture() == a.picture();
        assert!(same(json!({"record": {"replay_secs": 120, "limit_gb": 5, "mic_volume": 50, "folder": "/x"}})));
        assert!(!same(json!({"record": {"fps": 30}})));
        assert!(!same(json!({"record": {"audio_mic": true}})));
    }
}
