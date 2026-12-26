//! NVIDIA cards through NVML. The library is loaded at run time, so the program starts without the driver
//! (and then there is simply no GPU to show). A value the card does not report stays `None`.
use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};

type Dev = *mut c_void;
const OK: i32 = 0;
/// NVML's "not available" for a process's memory
const NO_VALUE: u64 = u64::MAX;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Memory {
    version: u32,
    total: u64,
    reserved: u64,
    free: u64,
    used: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ProcessInfo {
    pid: u32,
    used: u64,
    gpu_instance: u32,
    compute_instance: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ProcessSample {
    pid: u32,
    stamp: u64,
    sm: u32,
    mem: u32,
    enc: u32,
    dec: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Gpu {
    pub name: String,
    pub driver: String,
    pub usage: Option<u32>,
    pub encoder: Option<u32>,
    pub decoder: Option<u32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub temp: Option<u32>,
    pub fan: Option<u32>,
    pub core_mhz: Option<u32>,
    pub mem_mhz: Option<u32>,
    pub watts: Option<f64>,
    pub watts_limit: Option<f64>,
    /// generation now, lanes now, highest generation
    pub pcie: Option<(u32, u32, u32)>,
}

/// what one process takes of the cards
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Use {
    /// busiest engine, 0–100 (as Windows counts it)
    pub usage: f64,
    pub mem: u64,
}

pub struct Nvml {
    lib: Library,
    devices: Vec<Dev>,
    driver: String,
    /// newest process sample seen per card
    seen: Vec<u64>,
}

macro_rules! sym {
    ($lib:expr, $name:literal, fn($($a:ty),*)) => {{
        // SAFETY: the signature is the one of nvml.h for this symbol
        let s: Result<Symbol<unsafe extern "C" fn($($a),*) -> i32>, _> = unsafe { $lib.get($name) };
        s.ok()
    }};
}

fn text(buf: &[c_char]) -> String {
    // SAFETY: the buffer is zeroed before NVML writes into it and the last byte is never given away
    unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned()
}

impl Nvml {
    pub fn open() -> Option<Nvml> {
        // SAFETY: loading the driver's own library; its initialisers have no preconditions
        let lib = unsafe { Library::new("libnvidia-ml.so.1") }.ok()?;
        let init = sym!(lib, b"nvmlInit_v2", fn())?;
        // SAFETY: nvmlInit_v2 takes nothing
        if unsafe { init() } != OK {
            return None;
        }
        let count = sym!(lib, b"nvmlDeviceGetCount_v2", fn(*mut u32))?;
        let handle = sym!(lib, b"nvmlDeviceGetHandleByIndex_v2", fn(u32, *mut Dev))?;
        let mut n = 0;
        // SAFETY: n outlives the call
        if unsafe { count(&mut n) } != OK {
            return None;
        }
        let devices: Vec<Dev> = (0..n)
            .filter_map(|i| {
                let mut d: Dev = std::ptr::null_mut();
                // SAFETY: d outlives the call
                (unsafe { handle(i, &mut d) } == OK).then_some(d)
            })
            .collect();
        let mut buf = [0 as c_char; 96];
        if let Some(f) = sym!(lib, b"nvmlSystemGetDriverVersion", fn(*mut c_char, u32)) {
            // SAFETY: the length leaves the last byte as the terminator
            unsafe { f(buf.as_mut_ptr(), buf.len() as u32 - 1) };
        }
        let driver = text(&buf);
        let seen = vec![0; devices.len()];
        (!devices.is_empty()).then_some(Nvml { lib, devices, driver, seen })
    }

    fn one(&self, name: &[u8], d: Dev) -> Option<u32> {
        // SAFETY: every symbol asked through here is `(device, unsigned *)`
        let f: Symbol<unsafe extern "C" fn(Dev, *mut u32) -> i32> = unsafe { self.lib.get(name) }.ok()?;
        let mut v = 0;
        // SAFETY: v outlives the call
        (unsafe { f(d, &mut v) } == OK).then_some(v)
    }

    /// `(device, which, unsigned *)`
    fn of_kind(&self, name: &[u8], d: Dev, kind: u32) -> Option<u32> {
        // SAFETY: every symbol asked through here has this signature
        let f: Symbol<unsafe extern "C" fn(Dev, u32, *mut u32) -> i32> = unsafe { self.lib.get(name) }.ok()?;
        let mut v = 0;
        // SAFETY: v outlives the call
        (unsafe { f(d, kind, &mut v) } == OK).then_some(v)
    }

    /// encoder and decoder also report the period they measured
    fn video(&self, name: &[u8], d: Dev) -> Option<u32> {
        // SAFETY: `(device, unsigned *util, unsigned *period)`
        let f: Symbol<unsafe extern "C" fn(Dev, *mut u32, *mut u32) -> i32> = unsafe { self.lib.get(name) }.ok()?;
        let (mut v, mut period) = (0, 0);
        // SAFETY: both outlive the call
        (unsafe { f(d, &mut v, &mut period) } == OK).then_some(v)
    }

    fn card(&self, d: Dev) -> Gpu {
        let mut g = Gpu { driver: self.driver.clone(), ..Default::default() };
        let mut buf = [0 as c_char; 96];
        if let Some(f) = sym!(self.lib, b"nvmlDeviceGetName", fn(Dev, *mut c_char, u32)) {
            // SAFETY: the length leaves the last byte as the terminator
            unsafe { f(d, buf.as_mut_ptr(), buf.len() as u32 - 1) };
        }
        g.name = text(&buf);
        if let Some(f) = sym!(self.lib, b"nvmlDeviceGetUtilizationRates", fn(Dev, *mut Utilization)) {
            let mut u = Utilization::default();
            // SAFETY: u has the layout of nvmlUtilization_t
            if unsafe { f(d, &mut u) } == OK {
                g.usage = Some(u.gpu);
            }
        }
        if let Some(f) = sym!(self.lib, b"nvmlDeviceGetMemoryInfo_v2", fn(Dev, *mut Memory)) {
            let mut m = Memory { version: std::mem::size_of::<Memory>() as u32 | (2 << 24), ..Default::default() };
            // SAFETY: m has the layout of nvmlMemory_v2_t and says so in `version`
            if unsafe { f(d, &mut m) } == OK {
                (g.mem_used, g.mem_total) = (m.used, m.total);
            }
        }
        g.encoder = self.video(b"nvmlDeviceGetEncoderUtilization", d);
        g.decoder = self.video(b"nvmlDeviceGetDecoderUtilization", d);
        g.temp = self.of_kind(b"nvmlDeviceGetTemperature", d, 0);
        g.core_mhz = self.of_kind(b"nvmlDeviceGetClockInfo", d, 0);
        g.mem_mhz = self.of_kind(b"nvmlDeviceGetClockInfo", d, 2);
        g.fan = self.one(b"nvmlDeviceGetFanSpeed", d);
        g.watts = self.one(b"nvmlDeviceGetPowerUsage", d).map(|m| m as f64 / 1000.0);
        g.watts_limit = self.one(b"nvmlDeviceGetEnforcedPowerLimit", d).map(|m| m as f64 / 1000.0);
        g.pcie = (|| {
            Some((
                self.one(b"nvmlDeviceGetCurrPcieLinkGeneration", d)?,
                self.one(b"nvmlDeviceGetCurrPcieLinkWidth", d)?,
                self.one(b"nvmlDeviceGetMaxPcieLinkGeneration", d)?,
            ))
        })();
        g
    }

    fn memory_of(&self, name: &[u8], d: Dev) -> Vec<(u32, u64)> {
        // SAFETY: `(device, unsigned *count, nvmlProcessInfo_t *)`
        let Ok(f) = (unsafe { self.lib.get::<unsafe extern "C" fn(Dev, *mut u32, *mut ProcessInfo) -> i32>(name) }) else { return vec![] };
        let mut buf = vec![ProcessInfo::default(); 512];
        let mut n = buf.len() as u32;
        // SAFETY: n is the room in buf
        if unsafe { f(d, &mut n, buf.as_mut_ptr()) } != OK {
            return vec![];
        }
        buf.iter().take(n as usize).map(|p| (p.pid, if p.used == NO_VALUE { 0 } else { p.used })).collect()
    }

    fn samples(&self, d: Dev, since: u64) -> Vec<ProcessSample> {
        let Some(f) = sym!(self.lib, b"nvmlDeviceGetProcessUtilization", fn(Dev, *mut ProcessSample, *mut u32, u64)) else { return vec![] };
        let mut buf = vec![ProcessSample::default(); 512];
        let mut n = buf.len() as u32;
        // SAFETY: n is the room in buf
        if unsafe { f(d, buf.as_mut_ptr(), &mut n, since) } != OK {
            return vec![];
        }
        buf.truncate(n as usize);
        buf
    }

    /// every card, and what each process takes of them together
    pub fn read(&mut self) -> (Vec<Gpu>, HashMap<u32, Use>) {
        let mut cards = vec![];
        let mut procs: HashMap<u32, Use> = HashMap::new();
        for i in 0..self.devices.len() {
            let d = self.devices[i];
            cards.push(self.card(d));
            // a process can be on both lists with the same memory
            let mut mem: HashMap<u32, u64> = HashMap::new();
            for name in [&b"nvmlDeviceGetGraphicsRunningProcesses_v3"[..], b"nvmlDeviceGetComputeRunningProcesses_v3"] {
                for (pid, used) in self.memory_of(name, d) {
                    let m = mem.entry(pid).or_default();
                    *m = (*m).max(used);
                }
            }
            for (pid, used) in mem {
                procs.entry(pid).or_default().mem += used;
            }
            let samples = self.samples(d, self.seen[i]);
            self.seen[i] = samples.iter().map(|s| s.stamp).fold(self.seen[i], u64::max);
            for (pid, usage) in newest(&samples) {
                let u = procs.entry(pid).or_default();
                u.usage = (u.usage + usage).min(100.0);
            }
        }
        (cards, procs)
    }
}

/// the latest sample of each process, as the load of its busiest engine
fn newest(samples: &[ProcessSample]) -> HashMap<u32, f64> {
    let mut last: HashMap<u32, &ProcessSample> = HashMap::new();
    for s in samples {
        if last.get(&s.pid).is_none_or(|o| o.stamp < s.stamp) {
            last.insert(s.pid, s);
        }
    }
    // a value above 100 is a broken sample
    last.into_iter().map(|(p, s)| (p, [s.sm, s.enc, s.dec].into_iter().filter(|v| *v <= 100).max().unwrap_or(0) as f64)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_sample_wins_and_the_busiest_engine_counts() {
        let s = |pid, stamp, sm, dec| ProcessSample { pid, stamp, sm, dec, ..Default::default() };
        let got = newest(&[s(1, 2, 10, 40), s(1, 1, 90, 0), s(2, 1, 4_000_000, 3)]);
        assert_eq!((got[&1], got[&2]), (40.0, 3.0));
    }

    /// prints what the card of this machine says: `cargo test -p kvarts-taskmgr real_card -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_card() {
        let mut n = Nvml::open().expect("no NVIDIA card");
        n.read();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let (cards, procs) = n.read();
        println!("{cards:#?}\n{procs:?}");
    }
}
