//! The replay buffer: the last encoded packets, in blocks of 1 MiB that are used again and again.
//!
//! Packets are written one after another into an endless byte stream cut into blocks, so the memory in use is the
//! size of the packets plus at most two blocks, and nothing is allocated once the buffer is full. It always starts
//! at a key frame. A save takes the full blocks by reference: they are not copied, and recording goes on meanwhile.
use std::{
    collections::VecDeque,
    fs::File,
    io,
    os::fd::AsRawFd,
    os::unix::fs::{FileExt, OpenOptionsExt},
    path::Path,
    sync::{Arc, Mutex},
};

pub const BLOCK: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Packet {
    /// 0 = the picture, then the sound tracks
    pub track: u8,
    pub key: bool,
    /// nanoseconds
    pub pts: u64,
    pub dur: u64,
    /// place in the byte stream
    off: u64,
    len: u32,
}

impl Packet {
    pub fn len(&self) -> usize {
        self.len as usize
    }
}

/// a block of the file, given back when nobody reads it any more
struct Slot {
    n: u64,
    free: Arc<Mutex<Vec<u64>>>,
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.free.lock().unwrap().push(self.n);
    }
}

#[derive(Clone)]
enum Block {
    Ram(Arc<Box<[u8]>>),
    Disk(Arc<Slot>),
}

struct Disk {
    file: Arc<File>,
    free: Arc<Mutex<Vec<u64>>>,
    slots: u64,
    /// written, but maybe still in the page cache
    last: Option<u64>,
}

impl Disk {
    /// a file without a name: nothing is left behind, however the engine ends
    fn new(dir: &Path) -> io::Result<Self> {
        let mut o = File::options();
        o.read(true).write(true).mode(0o600);
        let file = o.clone().custom_flags(libc::O_TMPFILE).open(dir).or_else(|_| {
            let p = dir.join(format!(".kvarts-replay-{}", std::process::id()));
            let f = o.create_new(true).open(&p)?;
            std::fs::remove_file(&p)?;
            Ok::<_, io::Error>(f)
        })?;
        Ok(Self { file: Arc::new(file), free: Arc::default(), slots: 0, last: None })
    }

    fn write(&mut self, data: &[u8]) -> io::Result<Block> {
        let n = self.free.lock().unwrap().pop().unwrap_or_else(|| {
            self.slots += 1;
            self.slots - 1
        });
        let slot = Arc::new(Slot { n, free: self.free.clone() });
        self.file.write_all_at(data, n * BLOCK as u64)?;
        let (fd, at) = (self.file.as_raw_fd(), |n: u64| (n * BLOCK as u64) as i64);
        // the point of a buffer on the disk is free memory: push this block out, drop the one before from the cache
        unsafe {
            libc::sync_file_range(fd, at(n), BLOCK as i64, libc::SYNC_FILE_RANGE_WRITE);
            if let Some(p) = self.last.replace(n) {
                libc::sync_file_range(fd, at(p), BLOCK as i64, libc::SYNC_FILE_RANGE_WAIT_BEFORE | libc::SYNC_FILE_RANGE_WRITE | libc::SYNC_FILE_RANGE_WAIT_AFTER);
                libc::posix_fadvise(fd, at(p), BLOCK as i64, libc::POSIX_FADV_DONTNEED);
            }
        }
        Ok(Block::Disk(slot))
    }
}

pub struct Ring {
    window: u64,
    max_bytes: u64,
    disk: Option<Disk>,
    /// the full blocks; the first one is number `first` of the stream
    blocks: VecDeque<Block>,
    first: u64,
    /// the block being filled
    tail: Box<[u8]>,
    head: u64,
    spare: Vec<Box<[u8]>>,
    packets: VecDeque<Packet>,
    /// how many packets ever left at the front
    gone: u64,
    /// the key frames of the picture, as numbers of packets
    keys: VecDeque<u64>,
    newest: u64,
}

impl Ring {
    pub fn new(secs: u32, max_mb: u32, disk: Option<&Path>) -> io::Result<Self> {
        Ok(Self {
            window: secs as u64 * 1_000_000_000,
            max_bytes: (max_mb as u64) << 20,
            disk: disk.map(Disk::new).transpose()?,
            blocks: VecDeque::new(),
            first: 0,
            tail: vec![0; BLOCK].into(),
            head: 0,
            spare: vec![],
            packets: VecDeque::new(),
            gone: 0,
            keys: VecDeque::new(),
            newest: 0,
        })
    }

    pub fn limit(&mut self, secs: u32, max_mb: u32) {
        self.window = secs as u64 * 1_000_000_000;
        self.max_bytes = (max_mb as u64) << 20;
        self.trim();
        self.spare.clear();
    }

    pub fn push(&mut self, track: u8, key: bool, pts: u64, dur: u64, data: &[u8]) -> io::Result<()> {
        let picture_key = track == 0 && key;
        if self.packets.is_empty() && !picture_key {
            return Ok(());
        }
        let off = self.head;
        let mut rest = data;
        while !rest.is_empty() {
            let at = (self.head % BLOCK as u64) as usize;
            let n = rest.len().min(BLOCK - at);
            self.tail[at..at + n].copy_from_slice(&rest[..n]);
            self.head += n as u64;
            rest = &rest[n..];
            if at + n == BLOCK {
                self.seal()?;
            }
        }
        if picture_key {
            self.keys.push_back(self.gone + self.packets.len() as u64);
        }
        self.packets.push_back(Packet { track, key, pts, dur, off, len: data.len() as u32 });
        self.newest = self.newest.max(pts + dur);
        self.trim();
        Ok(())
    }

    fn seal(&mut self) -> io::Result<()> {
        let block = match &mut self.disk {
            Some(d) => d.write(&self.tail)?,
            None => {
                let next = self.spare.pop().unwrap_or_else(|| vec![0; BLOCK].into());
                Block::Ram(Arc::new(std::mem::replace(&mut self.tail, next)))
            }
        };
        self.blocks.push_back(block);
        Ok(())
    }

    fn at(&self, seq: u64) -> &Packet {
        &self.packets[(seq - self.gone) as usize]
    }

    pub fn bytes(&self) -> u64 {
        self.packets.front().map_or(0, |p| self.head - p.off)
    }

    pub fn nanos(&self) -> u64 {
        self.packets.front().map_or(0, |p| self.newest.saturating_sub(p.pts))
    }

    /// drop whole groups of pictures from the front while the next one still covers the window, or is all that fits
    fn trim(&mut self) {
        while let Some(&next) = self.keys.get(1) {
            let covers = self.at(next).pts + self.window <= self.newest;
            if !covers && self.bytes() <= self.max_bytes {
                break;
            }
            self.packets.drain(..(next - self.gone) as usize);
            self.gone = next;
            self.keys.pop_front();
        }
        let Some(front) = self.packets.front() else { return };
        while self.first < front.off / BLOCK as u64 {
            let Some(b) = self.blocks.pop_front() else { break };
            self.first += 1;
            // one spare is enough for a steady stream; a block a save still reads is freed by the save
            if let (Block::Ram(b), true) = (b, self.spare.len() < 2) {
                self.spare.extend(Arc::try_unwrap(b).ok());
            }
        }
    }

    /// the last `secs` (from the key frame before), or all of it if it is shorter
    pub fn clip(&self, secs: u32) -> Option<Clip> {
        let from = self.newest.saturating_sub(secs as u64 * 1_000_000_000);
        let start = *self.keys.iter().rev().find(|k| self.at(**k).pts <= from).or(self.keys.front())?;
        let packets: Vec<Packet> = self.packets.range((start - self.gone) as usize..).copied().collect();
        let skip = packets[0].off / BLOCK as u64 - self.first;
        let filled = (self.head % BLOCK as u64) as usize;
        Some(Clip {
            nanos: self.newest - packets[0].pts,
            packets,
            first: self.first + skip,
            blocks: self.blocks.range(skip as usize..).cloned().collect(),
            tail: self.tail[..filled].into(),
            file: self.disk.as_ref().map(|d| d.file.clone()),
        })
    }
}

/// A part of the buffer, unaffected by what is recorded after it was taken.
pub struct Clip {
    pub packets: Vec<Packet>,
    pub nanos: u64,
    first: u64,
    blocks: Vec<Block>,
    tail: Box<[u8]>,
    file: Option<Arc<File>>,
}

impl Clip {
    pub fn read(&self, p: &Packet, out: &mut [u8]) -> io::Result<()> {
        let (mut off, mut out) = (p.off, out);
        while !out.is_empty() {
            let at = (off % BLOCK as u64) as usize;
            let n = out.len().min(BLOCK - at);
            let (now, rest) = out.split_at_mut(n);
            match (self.blocks.get((off / BLOCK as u64 - self.first) as usize), &self.file) {
                (Some(Block::Ram(b)), _) => now.copy_from_slice(&b[at..at + n]),
                (Some(Block::Disk(s)), Some(f)) => f.read_exact_at(now, s.n * BLOCK as u64 + at as u64)?,
                (Some(Block::Disk(_)), None) => return Err(io::Error::other("no buffer file")),
                (None, _) => now.copy_from_slice(&self.tail[at..at + n]),
            }
            off += n as u64;
            out = rest;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000_000;

    fn body(i: u64, len: usize) -> Vec<u8> {
        (0..len).map(|k| (i as usize * 31 + k) as u8).collect()
    }

    /// 10 pictures a second, a key frame every 2 s, a sound packet after each picture
    fn feed(r: &mut Ring, from: u64, to: u64, len: usize) {
        for i in from..to {
            let pts = i * S / 10;
            r.push(0, i % 20 == 0, pts, S / 10, &body(i, len)).unwrap();
            r.push(1, true, pts, S / 10, &body(i + 7, 300)).unwrap();
        }
    }

    fn check(c: &Clip, len: usize) {
        for p in &c.packets {
            let mut b = vec![0; p.len()];
            c.read(p, &mut b).unwrap();
            let i = p.pts / (S / 10);
            assert_eq!(b, if p.track == 0 { body(i, len) } else { body(i + 7, 300) }, "packet at {i}");
        }
    }

    #[test]
    fn keeps_the_window_and_starts_at_a_key_frame() {
        let mut r = Ring::new(10, 1000, None).unwrap();
        r.push(1, true, 0, 1, b"sound before the first picture").unwrap();
        r.push(0, false, 0, 1, b"not a key frame").unwrap();
        assert_eq!((r.bytes(), r.clip(5).is_none()), (0, true));
        feed(&mut r, 0, 1000, 50_000);
        assert!((10 * S..=12 * S).contains(&r.nanos()), "{}", r.nanos());
        let c = r.clip(10).unwrap();
        assert!(c.packets[0].key && c.packets[0].track == 0 && c.nanos >= 10 * S);
        check(&c, 50_000);
        let c = r.clip(3).unwrap();
        assert!((3 * S..=5 * S).contains(&c.nanos), "{}", c.nanos);
        check(&c, 50_000);
    }

    #[test]
    fn a_full_buffer_uses_its_blocks_again() {
        let mut r = Ring::new(10, 1000, None).unwrap();
        feed(&mut r, 0, 5000, 50_000);
        let blocks = r.blocks.len() + r.spare.len() + 1;
        assert!(blocks as u64 <= r.bytes() / BLOCK as u64 + 5, "{blocks} blocks for {} bytes", r.bytes());
    }

    #[test]
    fn the_size_limit_wins_over_the_length() {
        let mut r = Ring::new(600, 4, None).unwrap();
        feed(&mut r, 0, 2000, 50_000);
        assert!(r.bytes() <= 4 << 20, "{}", r.bytes());
        check(&r.clip(600).unwrap(), 50_000);
        r.limit(600, 2);
        assert!(r.bytes() <= 2 << 20);
    }

    #[test]
    fn a_clip_stays_whole_while_recording_goes_on() {
        for disk in [None, Some(std::env::temp_dir())] {
            let mut r = Ring::new(5, 1000, disk.as_deref()).unwrap();
            feed(&mut r, 0, 200, 120_000);
            let c = r.clip(5).unwrap();
            feed(&mut r, 200, 900, 120_000);
            check(&c, 120_000);
            check(&r.clip(5).unwrap(), 120_000);
            if let Some(d) = &r.disk {
                assert!(d.slots < 30, "{} slots", d.slots);
            }
        }
    }

    #[test]
    fn a_packet_larger_than_a_block_survives() {
        let mut r = Ring::new(5, 1000, None).unwrap();
        feed(&mut r, 0, 60, 2_500_000);
        check(&r.clip(2).unwrap(), 2_500_000);
    }
}
