//! Picture and sound in, encoded packets out. The picture stays on the graphics card until it is encoded.
use anyhow::{Context, Result};
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use kvarts_proto::{AudioInput, EngineJob};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// a key frame at least this often: a clip can only start at one
const KEY_EVERY: u64 = 2_000_000_000;

pub struct Sample {
    pub track: u8,
    pub key: bool,
    pub pts: u64,
    pub dur: u64,
    pub data: gst::Buffer,
}

pub type OnSample = Arc<dyn Fn(Sample, &gst::CapsRef) + Send + Sync>;

/// one way to encode the picture
#[derive(Debug, Clone, PartialEq)]
pub struct Encoder {
    pub label: String,
    /// from the source to the encoder's output
    chain: String,
    needs: Vec<&'static str>,
}

/// even sizes only: no encoder takes a chroma sample of half a pixel
const EVEN: &str = "width=(int)[2,16384,2],height=(int)[2,16384,2],pixel-aspect-ratio=1/1";

fn size(job: &EngineJob) -> String {
    // the width follows from the shape of the source
    if job.height == 0 { EVEN.into() } else { format!("width=(int)[2,16384,2],height={},pixel-aspect-ratio=1/1", job.height & !1) }
}

/// what to try, best first. `have` tells whether GStreamer has an element: the hardware ones are only there with the hardware
pub fn encoders(job: &EngineJob, have: &dyn Fn(&str) -> bool) -> Vec<Encoder> {
    let (kbps, cq, size) = (job.kbps, job.cq, size(job));
    let avg = kbps * 3 / 4;
    let gop = job.fps * 4;
    let mut out = vec![];
    let codecs: &[(&str, &str, &str)] = &[
        ("h264", "H.264", "video/x-h264,stream-format=avc,alignment=au"),
        ("hevc", "HEVC", "video/x-h265,stream-format=hvc1,alignment=au"),
        ("av1", "AV1", "av1parse ! video/x-av1,stream-format=obu-stream,alignment=tu"),
    ];
    let mut order: Vec<_> = codecs.iter().filter(|c| c.0 == job.codec).collect();
    order.extend(codecs.iter().filter(|c| c.0 == "h264" && job.codec != "h264"));
    for (codec, label, caps) in order.into_iter().filter(|_| !job.software) {
        let id = match *codec {
            "h264" => "h264",
            "hevc" => "h265",
            _ => "av1",
        };
        // the scaler only takes RGBA, which is what the compositor gives; the conversion comes last
        // `fit` only draws when the source has another shape than the file: see `fix_size`
        let gl = "glupload ! glcolorconvert ! glcolorscale ! gltransformation name=fit ortho=true ! glcolorconvert";
        // NV12 on the card takes less than half the memory of RGB, and names the colours for the player
        let nv12 = format!("video/x-raw(memory:GLMemory),format=NV12,colorimetry=bt709,{size}");
        for el in [["nvautogpuh264enc", "nvautogpuh265enc", "nvautogpuav1enc"], ["nvh264enc", "nvh265enc", "nvav1enc"]].map(|v| match id {
            "h264" => v[0],
            "h265" => v[1],
            _ => v[2],
        }) {
            let props = "preset=p4 tune=high-quality rc-mode=vbr";
            out.push(Encoder {
                label: format!("{label} · NVENC"),
                chain: format!("{gl} ! capsfilter name=size caps=\"{nv12}\" ! {el} name=enc {props} bitrate={avg} max-bitrate={kbps} const-quality={cq} gop-size={gop} ! {caps}"),
                needs: if id == "av1" { vec![el, "glupload", "av1parse"] } else { vec![el, "glupload"] },
            });
        }
        for el in match id {
            "h264" => ["vah264enc", "vah264lpenc"],
            "h265" => ["vah265enc", "vah265lpenc"],
            _ => ["vaav1enc", "vaav1lpenc"],
        } {
            out.push(Encoder {
                label: format!("{label} · VA-API"),
                chain: format!("vapostproc ! capsfilter name=size caps=\"video/x-raw(memory:VAMemory),format=NV12,{size}\" ! {el} name=enc rate-control=vbr bitrate={avg} key-int-max={gop} b-frames=0 ! {}", if id == "h264" { "h264parse ! video/x-h264,stream-format=avc,alignment=au" } else if id == "h265" { "h265parse ! video/x-h265,stream-format=hvc1,alignment=au" } else { "av1parse ! video/x-av1,stream-format=obu-stream,alignment=tu" }),
                needs: vec![el, "vapostproc", ["h264parse", "h265parse", "av1parse"][["h264", "h265", "av1"].iter().position(|c| *c == id).unwrap()]],
            });
        }
    }
    out.push(Encoder {
        label: "H.264 · CPU".into(),
        chain: format!("videoconvert ! videoscale ! capsfilter name=size caps=\"video/x-raw,format=I420,{size}\" ! x264enc name=enc tune=zerolatency speed-preset=ultrafast pass=qual quantizer={cq} vbv-buf-capacity=1000 bitrate={kbps} key-int-max={gop} ! video/x-h264,stream-format=avc,alignment=au"),
        needs: vec!["x264enc"],
    });
    out.retain(|e| e.needs.iter().all(|n| have(n)));
    out
}

/// a PipeWire name inside a quoted structure inside a quoted property; None = not a name PipeWire makes
fn node_name(s: &str) -> Option<&str> {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-:+".contains(&b)).then_some(s)
}

fn audio_input(i: usize, a: &AudioInput) -> String {
    let props = if a.playback { "props,media.role=Screen,node.name=kvarts-record-system,stream.capture.sink=true" } else { "props,media.role=Screen,node.name=kvarts-record-mic" };
    // only a microphone can be silenced while it runs
    let name = if a.playback { String::new() } else { format!("name=mic{i} ") };
    let target = node_name(&a.device).filter(|d| !d.is_empty()).map(|d| format!("target-object={d}")).unwrap_or_default();
    // the sound of "the output device" moves with it: other headphones, or the equalizer's filter coming or going,
    // must not end the recording's sound. A device picked by name is never swapped for another one
    let props = if a.playback && target.is_empty() { format!("{props},node.dont-reconnect=false") } else { props.to_string() };
    format!(
        " pipewiresrc name=audio{i} {target} do-timestamp=true stream-properties=\"{props}\" ! audioconvert ! audioresample ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! volume {name}volume={:.2} ! queue ! mix{{MIX}}.",
        a.volume.clamp(0.0, 4.0)
    )
}

/// the sound part: a mixer per track. Silence always runs through it, so an idle output device or a missing
/// microphone leaves quiet in the track instead of a hole that shifts the rest.
pub fn audio(job: &EngineJob, enc: &str) -> (String, usize) {
    let groups: Vec<Vec<(usize, &AudioInput)>> = match job.separate {
        _ if job.audio.is_empty() => vec![],
        true => job.audio.iter().enumerate().map(|a| vec![a]).collect(),
        false => vec![job.audio.iter().enumerate().collect()],
    };
    let mut text = String::new();
    for (n, g) in groups.iter().enumerate() {
        text += &format!(
            " audiomixer name=mix{n} ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! audioconvert ! {enc} bitrate={} ! audio/mpeg,mpegversion=4,stream-format=raw ! appsink name=out{} sync=false async=false max-buffers=200 audiotestsrc is-live=true wave=silence ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! mix{n}.",
            job.audio_kbps * 1000,
            n + 1
        );
        for (i, a) in g {
            text += &audio_input(*i, a).replace("{MIX}", &n.to_string());
        }
    }
    (text, groups.len())
}

pub fn video(enc: &Encoder, source: &str) -> String {
    format!("{source} ! identity name=rate silent=true ! queue max-size-buffers=2 max-size-bytes=0 max-size-time=0 ! {} ! appsink name=out0 sync=false max-buffers=60", enc.chain)
}

/// the picture of a PipeWire node; a still screen repeats its last picture twice a second, so the clip has no hole.
/// No `on-disconnect=eos`: the source reconnects by itself when the format is agreed on again, right after the first
/// picture, and that would end the stream. A stream that really closed is reported by kvarts-wmd.
pub fn screen(node: u32) -> String {
    format!("pipewiresrc name=screen path={node} do-timestamp=true keepalive-time=500")
}

/// how much of the file's width and height a picture of another shape takes. A rounded edge pixel is no other shape.
fn borders(now: (i32, i32), file: (i32, i32)) -> (f32, f32) {
    let ratio = (now.0 as f32 * file.1 as f32) / (now.1.max(1) as f32 * file.0.max(1) as f32);
    match ratio {
        r if (r - 1.0).abs() < 0.01 => (1.0, 1.0),
        r if r < 1.0 => (r, 1.0),
        r => (1.0, 1.0 / r),
    }
}

/// which pictures to keep for a steady rate
struct Pace {
    step: u64,
    next: u64,
}

impl Pace {
    fn new(fps: u32) -> Self {
        Self { step: 1_000_000_000 / fps.max(1) as u64, next: 0 }
    }

    fn keep(&mut self, pts: u64) -> bool {
        // the clock went back: count anew
        if pts + 4 * self.step < self.next {
            self.next = pts;
        }
        // a monitor of exactly this rate jitters a little
        if pts + self.step / 4 < self.next {
            return false;
        }
        self.next = if pts > self.next + self.step { pts } else { self.next } + self.step;
        true
    }
}

pub struct Capture {
    pub pipeline: gst::Pipeline,
    pub tracks: usize,
    /// no picture is encoded: the recording is paused
    idle: Arc<AtomicBool>,
}

impl Capture {
    pub fn start(job: &EngineJob, enc: &Encoder, source: &str, on_sample: OnSample) -> Result<Self> {
        let aac = ["fdkaacenc", "avenc_aac", "voaacenc"].into_iter().find(|e| have(e));
        let (sound, groups) = aac.map(|e| audio(job, e)).unwrap_or_default();
        let text = video(enc, source) + &sound;
        let pipeline = gst::parse::launch(&text)?.downcast::<gst::Pipeline>().ok().context("not a pipeline")?;
        // one clock for picture and sound that does not stop with a device
        pipeline.use_clock(Some(&gst::SystemClock::obtain()));
        let me = Self { pipeline, tracks: groups + 1, idle: Arc::default() };
        me.free_source()?;
        me.limit_rate(job.fps)?;
        me.fix_size(job.fps)?;
        me.time_key_frames()?;
        for n in 0..me.tracks {
            let sink = me.pipeline.by_name(&format!("out{n}")).and_downcast::<gst_app::AppSink>().context("appsink")?;
            let f = on_sample.clone();
            sink.set_callbacks(
                gst_app::AppSinkCallbacks::builder()
                    .new_sample(move |s| {
                        let s = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                        if let (Some(b), Some(c)) = (s.buffer_owned(), s.caps()) {
                            // encoders move their timestamps by hours to leave room for negative ones; only the
                            // running time is common to picture and sound
                            let time = s.segment().and_then(|g| g.downcast_ref::<gst::ClockTime>()).and_then(|g| g.to_running_time(b.pts()));
                            let Some(pts) = time.map(|t| t.nseconds()) else { return Ok(gst::FlowSuccess::Ok) };
                            let key = !b.flags().contains(gst::BufferFlags::DELTA_UNIT);
                            f(Sample { track: n as u8, key, pts, dur: b.duration().map_or(0, |d| d.nseconds()), data: b }, c);
                        }
                        Ok(gst::FlowSuccess::Ok)
                    })
                    .build(),
            );
        }
        me.pipeline.set_state(gst::State::Playing).context("the pipeline does not start")?;
        Ok(me)
    }

    /// the time samples are stamped with
    pub fn now(&self) -> u64 {
        self.pipeline.current_running_time().map_or(0, |t| t.nseconds())
    }

    /// The sound runs on, so that nothing has to find its way back into step; its packets are dropped later.
    pub fn idle(&self, on: bool) {
        self.idle.store(on, Ordering::Relaxed);
        if !on {
            if let Some(src) = self.pipeline.by_name("enc").and_then(|e| e.static_pad("src")) {
                src.send_event(gst_video::UpstreamForceKeyUnitEvent::builder().all_headers(false).build());
            }
        }
    }

    pub fn mute(&self, on: bool) {
        for e in self.pipeline.iterate_elements().into_iter().flatten().filter(|e| e.name().starts_with("mic")) {
            e.set_property("mute", on);
        }
    }

    /// KWin scales a stream to any size its client asks for, and the source asks for whatever the chain below it takes.
    /// The encoder takes "160 and wider", so a whole monitor came 160 pixels wide. The source is told nothing about
    /// sizes: it gives the picture as it is, and only our own scaler changes it.
    fn free_source(&self) -> Result<()> {
        let pad = self.pipeline.by_name("rate").and_then(|e| e.static_pad("sink")).context("rate")?;
        // PULL: the answer, on its way back up
        pad.add_probe(gst::PadProbeType::QUERY_DOWNSTREAM | gst::PadProbeType::PULL, |_, info| {
            if let Some(gst::QueryViewMut::Caps(q)) = info.query_mut().map(|q| q.view_mut()) {
                if let Some(mut caps) = q.result_owned() {
                    for s in caps.make_mut().iter_mut() {
                        s.remove_fields(["width", "height"]);
                        // the source does not say it, and without it the next element guesses the smallest there is
                        s.set("pixel-aspect-ratio", gst::Fraction::new(1, 1));
                    }
                    q.set_result(&caps);
                }
            }
            gst::PadProbeReturn::Ok
        });
        Ok(())
    }

    /// KWin gives a picture for every change, up to the rate of the monitor. The ones above the wanted rate are given
    /// back at once. Not a `videorate`: it keeps one of the few screen buffers, `max-rate` does nothing to a stream of
    /// variable rate, and fixed caps reach the source and break its format negotiation.
    fn limit_rate(&self, fps: u32) -> Result<()> {
        let pad = self.pipeline.by_name("rate").and_then(|e| e.static_pad("sink")).context("rate")?;
        let pace = Mutex::new(Pace::new(fps));
        let idle = self.idle.clone();
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            match info.buffer().and_then(|b| b.pts()) {
                _ if idle.load(Ordering::Relaxed) => gst::PadProbeReturn::Drop,
                Some(t) if !pace.lock().unwrap().keep(t.nseconds()) => gst::PadProbeReturn::Drop,
                _ => gst::PadProbeReturn::Ok,
            }
        });
        Ok(())
    }

    /// The first picture decides the size of the file. A window that is resized or a game that changes the
    /// resolution is scaled to it: a track cannot change its size. It keeps its shape, the rest is black (`videoscale`
    /// and `vapostproc` add the borders themselves, the scaler of the GL chain cannot).
    /// The encoder is also told the rate here: it shares out the bits by it, and the source says "variable".
    fn fix_size(&self, fps: u32) -> Result<()> {
        let filter = self.pipeline.by_name("size").context("size")?;
        let pad = filter.static_pad("src").context("pad")?;
        let filter = filter.downgrade();
        let fixed = AtomicBool::new(false);
        pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
            let Some(e) = info.event() else { return gst::PadProbeReturn::Ok };
            let gst::EventView::Caps(c) = e.view() else { return gst::PadProbeReturn::Ok };
            let mut told = c.caps_owned();
            told.make_mut().set("framerate", gst::Fraction::new(fps as i32, 1));
            let told = gst::event::Caps::new(&told);
            if let (false, Some(f), Some(s)) = (fixed.swap(true, Ordering::Relaxed), filter.upgrade(), c.caps().structure(0)) {
                if let (Ok(w), Ok(h)) = (s.get::<i32>("width"), s.get::<i32>("height")) {
                    let mut caps = f.property::<gst::Caps>("caps");
                    let caps_mut = caps.make_mut();
                    caps_mut.set("width", w);
                    caps_mut.set("height", h);
                    // changing it from inside the negotiation would wait for itself
                    f.call_async(move |f| f.set_property("caps", &caps));
                }
            }
            info.data = Some(gst::PadProbeData::Event(told));
            gst::PadProbeReturn::Ok
        });
        let Some(fit) = self.pipeline.by_name("fit") else { return Ok(()) };
        let size = self.pipeline.by_name("size").context("size")?.downgrade();
        let source = self.pipeline.by_name("rate").and_then(|e| e.static_pad("src")).context("rate")?;
        let fit = fit.downgrade();
        source.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
            let Some(gst::EventView::Caps(c)) = info.event().map(|e| e.view()) else { return gst::PadProbeReturn::Ok };
            let shape = |s: &gst::StructureRef| Some((s.get::<i32>("width").ok()?, s.get::<i32>("height").ok()?));
            if let (Some(fit), Some(size), Some(now)) = (fit.upgrade(), size.upgrade(), c.caps().structure(0).and_then(shape)) {
                // still a range before the first picture
                let file = size.property::<gst::Caps>("caps").structure(0).and_then(shape);
                let (x, y) = file.map_or((1.0, 1.0), |f| borders(now, f));
                fit.set_property("scale-x", x);
                fit.set_property("scale-y", y);
            }
            gst::PadProbeReturn::Ok
        });
        Ok(())
    }

    /// The encoder counts pictures between key frames, but a still screen gives two a second: ask by the clock.
    fn time_key_frames(&self) -> Result<()> {
        let enc = self.pipeline.by_name("enc").context("encoder")?;
        let last = Mutex::new(None::<u64>);
        enc.static_pad("sink").context("pad")?.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
            if let Some(pts) = info.buffer().and_then(|b| b.pts()).map(|t| t.nseconds()) {
                let mut last = last.lock().unwrap();
                if last.is_some_and(|l| pts < l + KEY_EVERY) {
                    return gst::PadProbeReturn::Ok;
                }
                if last.replace(pts).is_some() {
                    if let Some(src) = pad.parent_element().and_then(|e| e.static_pad("src")) {
                        src.send_event(gst_video::UpstreamForceKeyUnitEvent::builder().all_headers(false).build());
                    }
                }
            }
            gst::PadProbeReturn::Ok
        });
        Ok(())
    }
}

/// Stopping waits for the driver and for PipeWire, and has been seen to wait for ever. Nothing may depend on it: after
/// this time the process goes on without it, and the kernel takes everything back when it ends.
const TEARDOWN: std::time::Duration = std::time::Duration::from_secs(2);

impl Drop for Capture {
    fn drop(&mut self) {
        let pipeline = self.pipeline.clone();
        if !within(TEARDOWN, move || { let _ = pipeline.set_state(gst::State::Null); }) {
            eprintln!("kvarts-record-engine: the pipeline does not stop, leaving it");
        }
    }
}

/// did `f` end in this time? If not, it goes on in its own thread.
fn within(time: std::time::Duration, f: impl FnOnce() + Send + 'static) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        f();
        let _ = tx.send(());
    });
    rx.recv_timeout(time).is_ok()
}

pub fn have(element: &str) -> bool {
    gst::ElementFactory::find(element).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hangs_is_left_behind() {
        use std::time::Duration;
        assert!(within(Duration::from_secs(5), || {}));
        assert!(!within(Duration::from_millis(20), || std::thread::sleep(Duration::from_secs(60))));
    }

    #[test]
    fn a_picture_of_another_shape_gets_borders() {
        assert_eq!(borders((2560, 1440), (1920, 1080)), (1.0, 1.0));
        assert_eq!(borders((1001, 701), (1000, 700)), (1.0, 1.0));
        assert_eq!(borders((500, 1000), (1000, 1000)), (0.5, 1.0));
        assert_eq!(borders((2000, 1000), (1000, 1000)), (1.0, 0.5));
    }

    #[test]
    fn the_source_is_not_asked_for_a_size() {
        gst::init().unwrap();
        let text = "videotestsrc name=screen ! identity name=rate ! videoscale ! capsfilter name=size caps=\"video/x-raw,width=(int)[160,4096,2],height=720,pixel-aspect-ratio=1/1\" ! fakesink";
        let me = Capture { pipeline: gst::parse::launch(text).unwrap().downcast().unwrap(), tracks: 1, idle: Arc::default() };
        let ask = || me.pipeline.by_name("screen").unwrap().static_pad("src").unwrap().peer_query_caps(None);
        assert!(ask().iter().any(|s| s.has_field("width")));
        me.free_source().unwrap();
        assert!(!ask().is_empty() && ask().iter().all(|s| !s.has_field("width") && !s.has_field("height")));
    }

    #[test]
    fn a_steady_rate_from_a_faster_monitor() {
        let kept = |hz: u64, fps| {
            let mut p = Pace::new(fps);
            (0..hz * 10).filter(|i| p.keep(i * 1_000_000_000 / hz)).count()
        };
        for (hz, fps, want) in [(200, 60, 600), (144, 60, 600), (60, 60, 600), (165, 30, 300), (2, 60, 20), (60, 144, 600)] {
            assert!(kept(hz, fps).abs_diff(want) <= 2, "{hz} Hz at {fps}: {}", kept(hz, fps));
        }
        let mut p = Pace::new(60);
        assert!(p.keep(9_000_000_000) && p.keep(0) && !p.keep(1_000_000));
    }
    use kvarts_proto::EngineSink;

    pub fn job() -> EngineJob {
        EngineJob {
            node: 1,
            fps: 60,
            height: 0,
            codec: "av1".into(),
            software: false,
            kbps: 20000,
            cq: 23,
            audio: vec![],
            separate: false,
            audio_kbps: 160,
            sink: EngineSink::File { path: "/x".into() },
        }
    }

    #[test]
    fn falls_back_to_h264_and_then_to_the_processor() {
        let labels = |j: &EngineJob, have: &dyn Fn(&str) -> bool| encoders(j, have).into_iter().map(|e| e.label).collect::<Vec<_>>();
        let nv = |e: &str| !e.starts_with("va") && !e.starts_with("nvav1") && !e.starts_with("nvautogpuav1") && !e.starts_with("nvh");
        assert_eq!(labels(&job(), &nv), ["H.264 · NVENC", "H.264 · CPU"]);
        assert_eq!(labels(&job(), &|e| e == "x264enc"), ["H.264 · CPU"]);
        assert_eq!(labels(&EngineJob { software: true, ..job() }, &|_| true), ["H.264 · CPU"]);
        assert_eq!(labels(&job(), &|_| true)[0], "AV1 · NVENC");
    }

    #[test]
    fn a_track_per_input_only_when_asked() {
        let a = |playback| AudioInput { playback, device: String::new(), volume: 1.0 };
        let two = EngineJob { audio: vec![a(true), a(false)], ..job() };
        assert_eq!(audio(&two, "x").1, 1);
        assert_eq!(audio(&EngineJob { separate: true, ..two.clone() }, "x").1, 2);
        assert_eq!(audio(&job(), "x"), (String::new(), 0));
        assert_eq!(audio(&two, "x").0.matches("mix0.").count(), 3);
    }

    #[test]
    fn a_device_name_cannot_add_elements() {
        let a = AudioInput { playback: false, device: "x ! filesink location=/etc/passwd".into(), volume: 1.0 };
        assert!(!audio_input(0, &a).contains("filesink"));
        let a = AudioInput { device: "alsa_input.pci-0000_0b.analog-stereo".into(), ..a };
        assert!(audio_input(0, &a).contains("target-object=alsa_input.pci-0000_0b.analog-stereo"));
    }
}
