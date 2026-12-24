//! How long each live tick took.

use std::fmt;
use std::sync::Mutex;

/// Durations in microseconds: the tick count, mean, median, 99th percentile and maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub ticks: i64,
    pub mean_us: i64,
    pub p50_us: i64,
    pub p99_us: i64,
    pub max_us: i64,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ticks: mean {} us, p50 {} us, p99 {} us, max {} us",
            self.ticks, self.mean_us, self.p50_us, self.p99_us, self.max_us
        )
    }
}

struct Ring {
    ring: Vec<i64>,
    count: i64,
}

/// How long each live tick took on the game thread, the last `capacity` of them. Written by the game thread, read
/// by anyone through [`TickTimes::summary`].
pub struct TickTimes {
    ring: Mutex<Ring>,
}

impl TickTimes {
    pub fn new(capacity: usize) -> TickTimes {
        TickTimes { ring: Mutex::new(Ring { ring: vec![0; capacity], count: 0 }) }
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, Ring> {
        self.ring.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn add(&self, nanos: i64) {
        let mut r = self.locked();
        let at = (r.count % r.ring.len() as i64) as usize;
        r.count += 1;
        r.ring[at] = nanos / 1000;
    }

    /// The recorded ticks so far, and forgets them.
    pub fn drain(&self) -> Summary {
        let mut r = self.locked();
        let s = summary(&r);
        r.count = 0;
        s
    }

    pub fn summary(&self) -> Summary {
        summary(&self.locked())
    }
}

fn summary(r: &Ring) -> Summary {
    let n = r.count.min(r.ring.len() as i64) as usize;
    if n == 0 {
        return Summary { ticks: 0, mean_us: 0, p50_us: 0, p99_us: 0, max_us: 0 };
    }
    let mut sorted = r.ring[..n].to_vec();
    sorted.sort_unstable();
    let sum: i64 = sorted.iter().fold(0i64, |a, v| a.wrapping_add(*v));
    let p99 = (n - 1).min(((n as f64) * 0.99).ceil() as usize - 1);
    Summary {
        ticks: r.count,
        mean_us: sum / n as i64,
        p50_us: sorted[n / 2],
        p99_us: sorted[p99],
        max_us: sorted[n - 1],
    }
}
