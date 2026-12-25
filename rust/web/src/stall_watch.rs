//! `StallWatch`: logs each time the website's process did not run for `stall` or more: a thread of its own sleeps
//! [`PERIOD_MS`] at a time and logs when it woke that much late, one line:
//!
//! ```text
//! website stalled: 5120 ms, gc 0 ms
//! ```
//!
//! A Rust process has no collector (`SlowRequests::gc_millis`): a stall is the process held off the CPU (its cgroup's
//! quota, the box's load, its memory paged out).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::slow_requests;

pub const PERIOD_MS: u64 = 50;

/// Sleeps `ms`, as `Thread.sleep`.
pub type Sleeper = Box<dyn Fn(u64) + Send>;

pub struct StallWatch {
    closed: Arc<AtomicBool>,
}

impl StallWatch {
    pub fn new(stall: Duration, log: impl Fn(&str) + Send + 'static) -> StallWatch {
        StallWatch::with(stall, Box::new(|ms| std::thread::sleep(Duration::from_millis(ms))), log)
    }

    /// The thread ends at its next wake after [`close`](Self::close): a Rust thread's sleep cannot be interrupted.
    pub fn with(stall: Duration, sleeper: Sleeper, log: impl Fn(&str) + Send + 'static) -> StallWatch {
        let closed = Arc::new(AtomicBool::new(false));
        let stall_nanos = stall.as_nanos();
        let c = Arc::clone(&closed);
        std::thread::Builder::new()
            .name("website stall watch".into())
            .spawn(move || {
                while !c.load(Ordering::SeqCst) {
                    let gc0 = slow_requests::gc_millis();
                    let t0 = Instant::now();
                    sleeper(PERIOD_MS);
                    let late = t0.elapsed().as_nanos().saturating_sub(u128::from(PERIOD_MS) * 1_000_000);
                    if late >= stall_nanos && !c.load(Ordering::SeqCst) {
                        log(&format!(
                            "website stalled: {} ms, gc {} ms",
                            late / 1_000_000,
                            slow_requests::gc_millis() - gc0
                        ));
                    }
                }
            })
            .expect("a thread for the stall watch");
        StallWatch { closed }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}
