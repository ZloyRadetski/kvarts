//! The sound itself: PipeWire's own filter-chain, run as a small PipeWire of its own (kvarts-equalizer.service).
//! It is a "smart filter": WirePlumber puts it between the programs and the output device, so the chosen device
//! stays the default one and the volume keys keep working. Ten sections in a row take raw coefficients, which are
//! changed while it plays.

use crate::{dsp::Coeffs, model::Doc};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};

/// the node programs play into
pub const NODE: &str = "kvarts-equalizer";
/// the node the equalized sound comes out of (the window draws what it records there)
pub const OUTPUT: &str = "kvarts-equalizer.output";
const UNIT: &str = "kvarts-equalizer.service";

pub type Chain = [Coeffs; crate::dsp::MAX];

fn conf(chain: &Chain) -> String {
    let nodes: String = chain
        .iter()
        .enumerate()
        .map(|(i, k)| {
            format!(
                "          {{ type = builtin name = b{i} label = bq_raw config = {{ coefficients = [ {{ rate = {}, b0={:.12}, b1={:.12}, b2={:.12}, a0=1.0, a1={:.12}, a2={:.12} }} ] }} }}\n",
                crate::dsp::RATE as u32, k[0], k[1], k[2], k[3], k[4]
            )
        })
        .collect();
    let links: String = (1..chain.len()).map(|i| format!("          {{ output = \"b{}:Out\" input = \"b{i}:In\" }}\n", i - 1)).collect();
    let last = chain.len() - 1;
    format!(
        r#"context.properties = {{ log.level = 2 }}
context.spa-libs = {{ audio.convert.* = audioconvert/libspa-audioconvert support.* = support/libspa-support }}
context.modules = [
  {{ name = libpipewire-module-rt args = {{ }} flags = [ ifexists nofail ] }}
  {{ name = libpipewire-module-protocol-native }}
  {{ name = libpipewire-module-client-node }}
  {{ name = libpipewire-module-adapter }}
  {{ name = libpipewire-module-filter-chain
    args = {{
      node.description = "Kvarts Equalizer"
      media.name = "Kvarts Equalizer"
      audio.rate = {rate}
      audio.channels = 2
      audio.position = [ FL FR ]
      filter.graph = {{
        nodes = [
{nodes}        ]
        links = [
{links}        ]
        inputs = [ "b0:In" ]
        outputs = [ "b{last}:Out" ]
      }}
      capture.props = {{ node.name = "{NODE}" media.class = "Audio/Sink" filter.smart = true filter.smart.name = "{NODE}" }}
      playback.props = {{ node.name = "{OUTPUT}" node.passive = true }}
    }}
  }}
]
"#,
        rate = crate::dsp::RATE as u32
    )
}

/// `kvarts-equalizer run`, what the service starts: becomes the filter. Switched off, there is nothing to run.
pub fn run() -> anyhow::Result<()> {
    use std::os::unix::process::CommandExt;
    let doc = Doc::load();
    if !doc.on {
        return Ok(());
    }
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| anyhow::anyhow!("no XDG_RUNTIME_DIR"))?).join("kvarts");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("equalizer.conf");
    std::fs::write(&path, conf(&doc.chain(None)))?;
    Err(Command::new("pipewire").arg("-c").arg(path).exec().into())
}

fn start() {
    let _ = Command::new("systemctl").args(["--user", "start", "--no-block", UNIT]).status();
}

/// false: the filter is not there (not running, or not up yet)
fn set(chain: &Chain) -> bool {
    let mut p = String::from("{ params = [ ");
    for (i, k) in chain.iter().enumerate() {
        for (name, v) in ["b0", "b1", "b2", "a1", "a2"].iter().zip(k) {
            p += &format!("\"b{i}:{name}\" {v:.12} ");
        }
    }
    p += "] }";
    // pw-cli exits 0 even when it finds no such node: only its error line tells
    Command::new("pw-cli")
        .args(["set-param", NODE, "Props", &p])
        .stdout(Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success() && o.stderr.is_empty())
}

/// Send one setting and see it through: a filter that is switched on but not there is started and waited for.
/// A later setting in `newer` takes its place. False: the filter is on and does not come up.
fn deliver(mut now: (bool, Chain), newer: &Receiver<(bool, Chain)>) -> bool {
    let mut tries = 0;
    loop {
        now = newer.try_iter().last().unwrap_or(now);
        let (on, chain) = &now;
        // off and not running is as good as off
        if set(chain) || !on {
            return true;
        }
        if tries == 20 {
            return false;
        }
        if tries == 0 {
            start();
        }
        tries += 1;
        match newer.recv_timeout(Duration::from_millis(150)) {
            Ok(n) => now = n,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return true,
        }
    }
}

/// Settings go out from a thread of their own, so a dragged point never waits: only the latest is sent.
pub struct Feed {
    tx: Option<Sender<(bool, Chain)>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Feed {
    /// `report` hears after every setting whether the filter took it.
    pub fn new(report: impl Fn(bool) + Send + 'static) -> Feed {
        let (tx, rx) = channel::<(bool, Chain)>();
        let worker = std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                report(deliver(rx.try_iter().last().unwrap_or(first), &rx));
            }
        });
        Feed { tx: Some(tx), worker: Some(worker) }
    }

    pub fn send(&self, doc: &Doc, solo: Option<usize>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send((doc.on, doc.chain(solo)));
        }
    }
}

impl Drop for Feed {
    /// the last setting still arrives (a band listened to alone is given back when the window closes)
    fn drop(&mut self) {
        self.tx = None;
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configuration_chains_every_section() {
        let c = conf(&Doc::default().chain(None));
        assert_eq!(c.matches("label = bq_raw").count(), crate::dsp::MAX);
        assert!(c.contains(r#"{ output = "b8:Out" input = "b9:In" }"#) && c.contains(r#"outputs = [ "b9:Out" ]"#));
        assert_eq!(c.matches('{').count(), c.matches('}').count());
    }
}
