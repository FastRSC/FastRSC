//! The stall watch: each world's game thread beats as each tick ends, and a thread of the watch's own looks four times a
//! second. A thread that has not beaten for the stall's length is told of once ([`Watched::stalled`], which dumps the
//! stacks and the recorder and alerts), and again only after it has beaten since ([`Watched::resumed`]). A look that
//! comes late (the whole process, or the watch, held) judges nothing.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

/// What a stall does: the world's own report and alert.
pub trait Watched: Send + Sync {
    /// No beat for `seconds`, the thread `tid`.
    fn stalled(&self, tid: i32, seconds: i64);
    /// A beat again, after `seconds` stalled.
    fn resumed(&self, seconds: i64);
}

pub struct Beat {
    tid: i32,
    /// Monotonic ns of the last beat; 0 while not watched.
    last: AtomicI64,
    stalled_since: AtomicI64,
    stalled: AtomicBool,
    watched: Box<dyn Watched>,
}

impl Beat {
    /// A tick ended.
    #[inline]
    pub fn beat(&self) {
        self.last.store(crate::clock::mono_ns().max(1), Ordering::Relaxed);
    }

    /// Not watched until the next beat (a stop's wait).
    pub fn pause(&self) {
        self.last.store(0, Ordering::Relaxed);
    }
}

struct Watch {
    stall_ns: i64,
    beats: Mutex<Vec<Weak<Beat>>>,
}

static WATCH: OnceLock<Watch> = OnceLock::new();
const LOOK: Duration = Duration::from_millis(250);

/// The calling thread watched, told to `watched`, until the beat is dropped. The first call starts the watch, with a
/// stall of `stall`.
pub fn watch(stall: Duration, watched: Box<dyn Watched>) -> Arc<Beat> {
    let w = WATCH.get_or_init(|| {
        std::thread::Builder::new()
            .name("stall watch".to_string())
            .spawn(|| {
                let mut last_look = crate::clock::mono_ns();
                loop {
                    std::thread::sleep(LOOK);
                    let now = crate::clock::mono_ns();
                    let late = now - last_look > 8 * LOOK.as_nanos() as i64;
                    last_look = now;
                    if !late && let Some(w) = WATCH.get() {
                        w.look(now);
                    }
                }
            })
            .expect("the stall watch's thread");
        Watch { stall_ns: stall.as_nanos() as i64, beats: Mutex::new(Vec::new()) }
    });
    // SAFETY: gettid has no preconditions.
    let tid = unsafe { libc::gettid() };
    let b = Arc::new(Beat {
        tid,
        last: AtomicI64::new(0),
        stalled_since: AtomicI64::new(0),
        stalled: AtomicBool::new(false),
        watched,
    });
    b.beat();
    w.beats.lock().unwrap_or_else(PoisonError::into_inner).push(Arc::downgrade(&b));
    b
}

impl Watch {
    fn look(&self, now: i64) {
        let beats: Vec<Arc<Beat>> = {
            let mut all = self.beats.lock().unwrap_or_else(PoisonError::into_inner);
            all.retain(|b| b.strong_count() > 0);
            all.iter().filter_map(Weak::upgrade).collect()
        };
        for b in beats {
            judge(&b, now, self.stall_ns);
        }
    }
}

fn judge(b: &Beat, now: i64, stall_ns: i64) {
    let last = b.last.load(Ordering::Relaxed);
    let stalled = b.stalled.load(Ordering::Relaxed);
    if last == 0 {
        b.stalled.store(false, Ordering::Relaxed);
        return;
    }
    if !stalled && now - last > stall_ns {
        b.stalled.store(true, Ordering::Relaxed);
        b.stalled_since.store(last, Ordering::Relaxed);
        crate::recorder::mark(crate::schema::Mark::Stall, 0, i64::from(b.tid), (now - last) / 1_000_000);
        b.watched.stalled(b.tid, (now - last) / 1_000_000_000);
    } else if stalled && last > b.stalled_since.load(Ordering::Relaxed) {
        b.stalled.store(false, Ordering::Relaxed);
        b.watched.resumed((last - b.stalled_since.load(Ordering::Relaxed)) / 1_000_000_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Told(Mutex<Vec<String>>);

    impl Watched for Arc<Told> {
        fn stalled(&self, _tid: i32, seconds: i64) {
            self.0.lock().unwrap().push(format!("stalled {seconds}"));
        }
        fn resumed(&self, seconds: i64) {
            self.0.lock().unwrap().push(format!("resumed {seconds}"));
        }
    }

    #[test]
    fn a_stall_is_told_once_and_again_only_after_a_beat() {
        let told = Arc::new(Told::default());
        let b = Beat {
            tid: 1,
            last: AtomicI64::new(1_000_000_000),
            stalled_since: AtomicI64::new(0),
            stalled: AtomicBool::new(false),
            watched: Box::new(told.clone()),
        };
        let s = 1_000_000_000;
        judge(&b, 5 * s, 5 * s);
        judge(&b, 7 * s, 5 * s);
        judge(&b, 8 * s, 5 * s);
        b.last.store(9 * s, Ordering::Relaxed);
        judge(&b, 9 * s, 5 * s);
        judge(&b, 15 * s, 5 * s);
        b.pause();
        judge(&b, 30 * s, 5 * s);
        assert_eq!(*told.0.lock().unwrap(), ["stalled 6", "resumed 8", "stalled 6"]);
    }
}
