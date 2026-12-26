//! What was removed last, kept so that `undo` can bring it back: until the next removal or `UNDO_FOR`, then it is
//! gone for good. The clipboard, the shelf and the notification history keep theirs this way.
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

pub const UNDO_FOR: Duration = Duration::from_secs(30);

pub struct Undo<T> {
    held: Mutex<Held<T>>,
}

struct Held<T> {
    last: u64,
    /// its number, when it was removed, and itself
    what: Option<(u64, SystemTime, T)>,
}

impl<T> Default for Undo<T> {
    fn default() -> Self {
        Undo { held: Mutex::new(Held { last: 0, what: None }) }
    }
}

impl<T> Undo<T> {
    fn lock(&self) -> MutexGuard<'_, Held<T>> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keeps `what`. The number goes to `expire` when the time is over; what was kept before is gone for good and
    /// comes back to the caller, to delete whatever it has on disk.
    pub fn keep(&self, what: T) -> (u64, Option<T>) {
        let mut h = self.lock();
        h.last += 1;
        let n = h.last;
        let old = h.what.replace((n, SystemTime::now(), what));
        (n, old.map(|x| x.2))
    }

    /// For `undo`: None when there is nothing or it is too late. The clock of the wall is asked too: the timer of the
    /// daemon stands still while the computer sleeps.
    pub fn take(&self) -> Result<Option<T>, T> {
        match self.lock().what.take() {
            Some((_, at, what)) if at.elapsed().is_ok_and(|d| d > UNDO_FOR) => Err(what),
            x => Ok(x.map(|x| x.2)),
        }
    }

    /// The time of number `n` is over; None if something newer is kept, or it was taken back
    pub fn expire(&self, n: u64) -> Option<T> {
        let mut h = self.lock();
        match &h.what {
            Some((m, ..)) if *m == n => h.what.take().map(|x| x.2),
            _ => None,
        }
    }

    /// Look at what is kept: its files must stay on disk that long
    pub fn peek<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        f(self.lock().what.as_ref().map(|x| &x.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_removal_comes_back_and_not_after_its_time() {
        let u = Undo::<&str>::default();
        let (a, old) = u.keep("a");
        assert!(old.is_none());
        let (b, old) = u.keep("b");
        assert_eq!(old, Some("a"));
        assert_eq!(u.expire(a), None, "the timer of an older one does nothing");
        assert_eq!(u.take(), Ok(Some("b")));
        assert_eq!((u.take(), u.expire(b)), (Ok(None), None));
        let (c, _) = u.keep("c");
        assert_eq!(u.expire(c), Some("c"));
        assert_eq!(u.take(), Ok(None));
        u.keep("d");
        u.lock().what.as_mut().unwrap().1 -= UNDO_FOR * 2;
        assert_eq!(u.take(), Err("d"), "too late: it is handed out only to be deleted");
    }
}
