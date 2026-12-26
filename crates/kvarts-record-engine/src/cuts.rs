//! The pauses of a recording: which moments stay out of the file, and how far what follows moves back.

/// key pictures are asked for right after a pause; without one the decoder would lack what was left out
const VIDEO: u8 = 0;

#[derive(Default)]
pub struct Cuts {
    /// from, until; the last one is open while the recording is paused
    list: Vec<(u64, Option<u64>)>,
    wait_key: bool,
}

impl Cuts {
    pub fn pause(&mut self, now: u64) {
        if !self.paused() {
            self.list.push((now, None));
        }
    }

    pub fn resume(&mut self, now: u64) {
        if let Some((from, until @ None)) = self.list.last_mut() {
            *until = Some(now.max(*from));
            self.wait_key = true;
        }
    }

    pub fn paused(&self) -> bool {
        self.list.last().is_some_and(|c| c.1.is_none())
    }

    /// The time in the file of what was taken at `pts`, `None` = it is left out. An encoder gives its packets later
    /// than they were taken, so the time of the packet counts and not when it comes.
    pub fn place(&mut self, track: u8, key: bool, pts: u64) -> Option<u64> {
        let mut gone = 0;
        for (n, &(from, until)) in self.list.iter().enumerate() {
            if pts < from {
                break;
            }
            let until = until.filter(|u| pts >= *u)?;
            gone += until - from;
            if track == VIDEO && self.wait_key && n + 1 == self.list.len() {
                if !key {
                    return None;
                }
                self.wait_key = false;
            }
        }
        Some(pts - gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_leaves_no_hole() {
        let mut c = Cuts::default();
        assert_eq!(c.place(0, true, 5), Some(5));
        c.pause(10);
        assert!(c.paused());
        // taken before the pause, encoded after it
        assert_eq!(c.place(0, false, 9), Some(9));
        assert_eq!((c.place(0, true, 10), c.place(1, true, 15)), (None, None));
        c.resume(30);
        // sound goes on at once, the picture with the next key picture
        assert_eq!(c.place(1, true, 30), Some(10));
        assert_eq!(c.place(0, false, 31), None);
        assert_eq!(c.place(0, true, 32), Some(12));
        assert_eq!(c.place(0, false, 33), Some(13));
        // late sound of the pause and of before it
        assert_eq!((c.place(1, true, 29), c.place(1, true, 8)), (None, Some(8)));
        c.pause(40);
        c.resume(50);
        assert_eq!(c.place(1, true, 50), Some(20));
    }

    #[test]
    fn twice_is_once() {
        let mut c = Cuts::default();
        c.resume(5);
        assert_eq!(c.place(0, false, 6), Some(6));
        c.pause(10);
        c.pause(20);
        c.resume(30);
        c.resume(40);
        assert_eq!(c.place(1, true, 30), Some(10));
    }
}
