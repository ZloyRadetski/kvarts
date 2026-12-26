//! Writes encoded packets into an MP4 file; nothing is encoded again.
use crate::ring::Clip;
use anyhow::{Context, Result, bail};
use gstreamer as gst;
use gstreamer_app as gst_app;
use gst::prelude::*;
use std::{os::unix::fs::OpenOptionsExt, path::Path};

pub struct Muxer {
    pipeline: gst::Pipeline,
    tracks: Vec<gst_app::AppSrc>,
    /// pts of the first picture
    start: Option<u64>,
}

fn quoted(p: &Path) -> Result<String> {
    let s = p.to_str().context("the file name is not UTF-8")?;
    Ok(format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}

impl Muxer {
    /// `caps` per track, the picture first. `live`: the file is written for as long as the recording lasts, so it
    /// is laid out in fragments and stays playable if the power goes; the end turns it into an ordinary file.
    pub fn new(path: &Path, caps: &[gst::Caps], live: bool) -> Result<Self> {
        // ours alone, and never over an existing file
        std::fs::File::options().write(true).create_new(true).mode(0o600).open(path).with_context(|| path.display().to_string())?;
        let made = Self::open(path, caps, live);
        if made.is_err() {
            let _ = std::fs::remove_file(path);
        }
        made
    }

    fn open(path: &Path, caps: &[gst::Caps], live: bool) -> Result<Self> {
        if gst::ElementFactory::find("mp4mux").is_none() {
            bail!("GStreamer has no mp4mux: install gst-plugins-good");
        }
        let mode = if live { "fragment-duration=2000 fragment-mode=first-moov-then-finalise" } else { "" };
        let mut text = format!("mp4mux name=m {mode} ! filesink async=false location={}", quoted(path)?);
        let queue = if live { 32 } else { 4 } << 20;
        for i in 0..caps.len() {
            // the source can carry anything, so the muxer has to be told what each track is
            let pad = if i == 0 { "video_0".into() } else { format!("audio_{}", i - 1) };
            text += &format!(" appsrc name=t{i} format=time block=true max-bytes={queue} ! m.{pad}");
        }
        let pipeline = gst::parse::launch(&text)?.downcast::<gst::Pipeline>().ok().context("not a pipeline")?;
        let mut tracks = vec![];
        for (i, c) in caps.iter().enumerate() {
            let src = pipeline.by_name(&format!("t{i}")).and_downcast::<gst_app::AppSrc>().context("appsrc")?;
            src.set_caps(Some(c));
            tracks.push(src);
        }
        pipeline.set_state(gst::State::Playing)?;
        Ok(Self { pipeline, tracks, start: None })
    }

    pub fn push(&mut self, track: u8, key: bool, pts: u64, dur: u64, data: gst::Buffer) -> Result<()> {
        if self.start.is_none() && track == 0 && key {
            self.start = Some(pts);
        }
        // sound from before the first picture has nothing to go with
        let Some(at) = self.start.and_then(|s| pts.checked_sub(s)) else { return Ok(()) };
        let Some(src) = self.tracks.get(track as usize) else { return Ok(()) };
        let mut data = data;
        {
            let b = data.make_mut();
            b.set_pts(gst::ClockTime::from_nseconds(at));
            b.set_dts(gst::ClockTime::from_nseconds(at));
            b.set_duration(gst::ClockTime::from_nseconds(dur));
            b.set_flags(if key { gst::BufferFlags::empty() } else { gst::BufferFlags::DELTA_UNIT });
        }
        let pushed = src.push_buffer(data);
        // a full disk shows up on the bus, not here
        if let Some(e) = self.error() {
            bail!("{e}");
        }
        if pushed.is_err() {
            bail!("the file cannot be written");
        }
        Ok(())
    }

    fn error(&self) -> Option<String> {
        let m = self.pipeline.bus()?.pop_filtered(&[gst::MessageType::Error])?;
        match m.view() {
            gst::MessageView::Error(e) => Some(e.error().to_string()),
            _ => None,
        }
    }

    /// write the index; the file is complete when this returns
    pub fn finish(self) -> Result<()> {
        for t in &self.tracks {
            let _ = t.end_of_stream();
        }
        let bus = self.pipeline.bus().context("bus")?;
        let end = bus.timed_pop_filtered(gst::ClockTime::from_seconds(120), &[gst::MessageType::Eos, gst::MessageType::Error]);
        match end.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Eos(_)) => Ok(()),
            Some(gst::MessageView::Error(e)) => bail!("{}", e.error()),
            _ => bail!("the file was not finished in time"),
        }
    }
}

impl Drop for Muxer {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

/// a whole clip into `path`; a file that did not work out is removed
pub fn save(clip: &Clip, caps: &[gst::Caps], path: &Path) -> Result<()> {
    // under another name until it is whole: what stops halfway must not look like a recording
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = Path::new(&part);
    let _ = std::fs::remove_file(part);
    let write = || -> Result<()> {
        let mut m = Muxer::new(part, caps, false)?;
        for p in &clip.packets {
            let mut b = gst::Buffer::with_size(p.len())?;
            clip.read(p, b.get_mut().context("buffer")?.map_writable()?.as_mut_slice())?;
            m.push(p.track, p.key, p.pts, p.dur, b)?;
        }
        m.finish()?;
        // the name is taken first: a rename alone would write over an existing file
        std::fs::File::options().write(true).create_new(true).mode(0o600).open(path).with_context(|| path.display().to_string())?;
        std::fs::rename(part, path).inspect_err(|_| {
            let _ = std::fs::remove_file(path);
        })?;
        Ok(())
    };
    let done = write();
    if done.is_err() {
        let _ = std::fs::remove_file(part);
    }
    done
}
