//! kvarts-record-engine — encodes one screen stream for `kvarts-recordd`, which starts it with an `EngineJob` on
//! stdin and reads `EngineEvent`s from stdout. It is a process of its own so that GStreamer, the driver and the
//! buffer cost memory only while something is recorded: when it ends, all of that is given back.
mod cuts;
mod mux;
mod pipeline;
mod ring;

use anyhow::{Context, Result, bail};
use gst::prelude::*;
use gstreamer as gst;
use kvarts_proto::{EngineCommand, EngineEvent, EngineJob, EngineSink};
use pipeline::{Capture, OnSample, Sample};
use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

enum Msg {
    Do(EngineCommand),
    FirstPicture,
    /// from the bus: the element that failed and why
    Error(String, String),
    /// the file or the buffer cannot be written
    Broken(String),
    End,
}

fn say(e: &EngineEvent) {
    if let Ok(line) = serde_json::to_string(e) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}").and_then(|_| out.flush());
    }
}

enum Sink {
    Replay(ring::Ring),
    /// the file is opened when every track has shown what it is
    File { path: PathBuf, mux: Option<mux::Muxer>, cuts: cuts::Cuts, early: Vec<Sample> },
}

/// the most that is kept while the sound has not come, bytes
const EARLY: usize = 128 << 20;

struct Out {
    caps: Vec<Option<gst::Caps>>,
    sink: Sink,
    seen: bool,
    broken: bool,
}

impl Out {
    fn take(&mut self, s: Sample, caps: &gst::CapsRef) -> Result<()> {
        let known = self.caps.get_mut(s.track as usize).context("track")?;
        if known.is_none() {
            *known = Some(caps.to_owned());
        }
        match &mut self.sink {
            Sink::Replay(r) => r.push(s.track, s.key, s.pts, s.dur, &s.data.map_readable()?)?,
            Sink::File { path, mux, cuts, early } => {
                let Some(pts) = cuts.place(s.track, s.key, s.pts) else { return Ok(()) };
                early.push(Sample { pts, ..s });
                if mux.is_none() {
                    // The sound shows what it is a moment after the picture. What came before is kept: without the first
                    // key picture the file would begin at the next one, two seconds later.
                    let Some(caps) = self.caps.iter().cloned().collect::<Option<Vec<_>>>() else {
                        if early.iter().map(|s| s.data.size()).sum::<usize>() > EARLY {
                            bail!("no sound came");
                        }
                        return Ok(());
                    };
                    if !early.iter().any(|s| s.track == 0 && s.key) {
                        return Ok(());
                    }
                    *mux = Some(mux::Muxer::new(path, &caps, true)?);
                    // in step, or one track would fill its queue and wait for the other; the time counts from the picture
                    early.sort_by_key(|s| (s.pts, s.track));
                }
                for s in early.drain(..) {
                    mux.as_mut().context("the file")?.push(s.track, s.key, s.pts, s.dur, s.data)?;
                }
            }
        }
        Ok(())
    }
}

fn open(job: &EngineJob) -> Result<Sink> {
    Ok(match &job.sink {
        EngineSink::Replay { secs, max_mb, disk } => Sink::Replay(ring::Ring::new(*secs, *max_mb, disk.as_deref().map(Path::new)).context("the buffer")?),
        EngineSink::File { path } => Sink::File { path: path.into(), mux: None, cuts: Default::default(), early: vec![] },
    })
}

/// start with the best encoder that really gives a picture
fn start(job: &EngineJob, source: &str, tx: &mpsc::Sender<Msg>, rx: &mpsc::Receiver<Msg>) -> Result<(Capture, Arc<Mutex<Out>>, String)> {
    // now and not at the first save: by then the moment would be lost
    if !pipeline::have("mp4mux") {
        bail!("GStreamer has no mp4mux: install gst-plugins-good");
    }
    let mut why = "GStreamer has no H.264 encoder: install gst-plugins-ugly".to_string();
    for enc in pipeline::encoders(job, &pipeline::have) {
        let out = Arc::new(Mutex::new(Out { caps: vec![], sink: open(job)?, seen: false, broken: false }));
        let on_sample: OnSample = {
            let (out, tx) = (out.clone(), tx.clone());
            Arc::new(move |s, caps| {
                let mut o = out.lock().unwrap();
                if o.broken {
                    return;
                }
                if s.track == 0 && !std::mem::replace(&mut o.seen, true) {
                    let _ = tx.send(Msg::FirstPicture);
                }
                if let Err(e) = o.take(s, caps) {
                    o.broken = true;
                    let _ = tx.send(Msg::Broken(format!("{e:#}")));
                }
            })
        };
        // the callbacks wait for the number of tracks
        let mut held = out.lock().unwrap();
        let cap = match Capture::start(job, &enc, source, on_sample) {
            Ok(c) => c,
            Err(e) => {
                why = format!("{}: {e:#}", enc.label);
                eprintln!("kvarts-record-engine: {why}");
                continue;
            }
        };
        held.caps = vec![None; cap.tracks];
        drop(held);
        let bus = cap.pipeline.bus().context("bus")?;
        let to = tx.clone();
        bus.set_sync_handler(move |_, m| {
            match m.view() {
                gst::MessageView::Error(e) => {
                    let who = m.src().map(|s| s.path_string().to_string()).unwrap_or_default();
                    let _ = to.send(Msg::Error(who, e.error().to_string()));
                }
                gst::MessageView::Eos(_) => {
                    let _ = to.send(Msg::End);
                }
                _ => {}
            }
            gst::BusSyncReply::Drop
        });
        loop {
            match rx.recv_timeout(Duration::from_secs(8)) {
                Ok(Msg::FirstPicture) => return Ok((cap, out, enc.label)),
                Ok(Msg::Do(EngineCommand::Stop)) | Ok(Msg::End) => bail!("stopped before the first picture"),
                Ok(Msg::Error(who, e)) if is_sound(&who) => say(&EngineEvent::Warning { error: e }),
                Ok(Msg::Error(_, e)) | Ok(Msg::Broken(e)) => {
                    why = format!("{}: {e}", enc.label);
                    break;
                }
                Ok(Msg::Do(_)) => {}
                Err(_) => {
                    why = format!("{}: no picture came", enc.label);
                    break;
                }
            }
        }
        eprintln!("kvarts-record-engine: {why}");
        drop(cap);
        // what the failed try still had to say
        while rx.try_recv().is_ok() {}
    }
    bail!("{why}")
}

/// an error of a sound input does not end the recording
fn is_sound(path: &str) -> bool {
    path.contains("GstPipeWireSrc:audio")
}

fn run(source: Option<String>) -> Result<()> {
    let mut first = String::new();
    std::io::stdin().lock().read_line(&mut first)?;
    let job: EngineJob = serde_json::from_str(&first).context("the job")?;
    gst::init()?;
    let (tx, rx) = mpsc::channel();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if let Ok(c) = serde_json::from_str(&line) {
                    let _ = tx.send(Msg::Do(c));
                }
            }
            // recordd is gone: finish the file and leave
            let _ = tx.send(Msg::Do(EngineCommand::Stop));
        });
    }
    let source = source.unwrap_or_else(|| pipeline::screen(job.node));
    let (capture, out, encoder) = start(&job, &source, &tx, &rx)?;
    say(&EngineEvent::Started { encoder });
    let mut failed = None;
    let mut saving: Option<std::thread::JoinHandle<()>> = None;
    for m in rx.iter() {
        match m {
            Msg::Do(EngineCommand::Stop) | Msg::End => break,
            Msg::Error(who, e) if is_sound(&who) => say(&EngineEvent::Warning { error: e }),
            Msg::Error(_, e) | Msg::Broken(e) => {
                failed = Some(e);
                break;
            }
            Msg::FirstPicture => {}
            Msg::Do(EngineCommand::Limit { secs, max_mb }) => {
                if let Sink::Replay(r) = &mut out.lock().unwrap().sink {
                    r.limit(secs, max_mb);
                }
            }
            Msg::Do(EngineCommand::Measure) => {
                if let Sink::Replay(r) = &out.lock().unwrap().sink {
                    say(&EngineEvent::Filled { secs: (r.nanos() / 1_000_000_000) as u32, mb: (r.bytes() >> 20) as u32 });
                }
            }
            Msg::Do(EngineCommand::Pause { on }) => {
                if let Sink::File { cuts, .. } = &mut out.lock().unwrap().sink {
                    let now = capture.now();
                    if on { cuts.pause(now) } else { cuts.resume(now) }
                } else {
                    continue;
                }
                capture.idle(on);
            }
            Msg::Do(EngineCommand::Mute { on }) => capture.mute(on),
            Msg::Do(EngineCommand::Save { path, secs }) => {
                let taken = {
                    let o = out.lock().unwrap();
                    let caps = o.caps.iter().cloned().collect::<Option<Vec<_>>>();
                    match &o.sink {
                        Sink::Replay(r) => r.clip(secs).zip(caps),
                        _ => None,
                    }
                };
                let Some((clip, caps)) = taken else {
                    say(&EngineEvent::SaveFailed { error: "nothing is in the buffer yet".into() });
                    continue;
                };
                // one after another: two at once would only fight for the disk
                if let Some(t) = saving.take() {
                    let _ = t.join();
                }
                saving = Some(std::thread::spawn(move || {
                    let secs = (clip.nanos / 1_000_000_000) as u32;
                    let done = mux::save(&clip, &caps, Path::new(&path));
                    drop(clip);
                    unsafe { libc::malloc_trim(0) };
                    say(&match done {
                        Ok(()) => EngineEvent::Saved { path, secs },
                        Err(e) => EngineEvent::SaveFailed { error: format!("{e:#}") },
                    });
                }));
            }
        }
    }
    if let Some(t) = saving {
        let _ = t.join();
    }
    // the file first, it is what must not be lost; `broken` keeps the callbacks from opening it again
    let file = {
        let mut o = out.lock().unwrap();
        o.broken = true;
        match &mut o.sink {
            Sink::File { mux, .. } => Some(mux.take()),
            Sink::Replay(_) => None,
        }
    };
    let finished = match file {
        Some(Some(m)) => m.finish().context("the file"),
        Some(None) if failed.is_none() => Err(anyhow::anyhow!("nothing was recorded")),
        _ => Ok(()),
    };
    drop(capture);
    finished?;
    match failed {
        Some(e) => bail!("{e}"),
        None => Ok(()),
    }
}

fn main() {
    // `--source "videotestsrc is-live=true"`: a picture that is not the screen, for tests
    let args: Vec<String> = std::env::args().skip(1).collect();
    let source = match args.as_slice() {
        [flag, s] if flag == "--source" => Some(s.clone()),
        _ => None,
    };
    let code = match run(source) {
        Ok(()) => 0,
        Err(e) => {
            say(&EngineEvent::Failed { error: format!("{e:#}") });
            1
        }
    };
    // not `exit`: the driver's own cleanup would wait for threads of a pipeline that did not stop. `say` has flushed.
    unsafe { libc::_exit(code) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sound_inputs_may_fail() {
        assert!(is_sound("/GstPipeline:pipeline0/GstPipeWireSrc:audio0"));
        assert!(!is_sound("/GstPipeline:pipeline0/GstPipeWireSrc:screen"));
        assert!(!is_sound("/GstPipeline:pipeline0/GstAudioMixer:mix0"));
    }
}
