//! The recorder's clock: the CPU's time-stamp counter where there is one (x86-64: invariant on every CPU this runs on,
//! read in a few nanoseconds), else the monotonic clock's nanoseconds. Each chunk carries the counter's reading beside
//! the monotonic and the wall clock's, and the counter's rate measured since the process started, so a reader turns
//! any stamp into wall time.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The counter now.
#[inline]
pub fn stamp() -> u64 {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: rdtsc reads a register; every x86-64 CPU has it.
        unsafe { core::arch::x86_64::_rdtsc() }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        mono_ns() as u64
    }
}

/// `CLOCK_MONOTONIC` in nanoseconds.
pub fn mono_ns() -> i64 {
    clock(libc::CLOCK_MONOTONIC)
}

/// `CLOCK_REALTIME` in nanoseconds since the epoch.
pub fn real_ns() -> i64 {
    clock(libc::CLOCK_REALTIME)
}

/// `clock_gettime` of `id`, which is async-signal-safe.
pub fn clock(id: libc::clockid_t) -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a valid timespec to write.
    unsafe { libc::clock_gettime(id, &mut t) };
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

/// The calling thread's CPU time in nanoseconds.
pub fn thread_cpu_ns() -> i64 {
    clock(libc::CLOCK_THREAD_CPUTIME_ID)
}

/// Where a chunk's stamps stand against the clocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calibration {
    pub stamp: u64,
    pub mono_ns: i64,
    pub real_ns: i64,
    /// Counter ticks a nanosecond.
    pub per_ns: f64,
}

impl Calibration {
    /// Wall time, nanoseconds since the epoch, of the counter's `stamp`.
    pub fn real_of(&self, stamp: u64) -> i64 {
        self.real_ns + ((stamp as i128 - self.stamp as i128) as f64 / self.per_ns) as i64
    }

    /// Nanoseconds between two stamps.
    pub fn nanos(&self, from: u64, to: u64) -> i64 {
        ((to as i128 - from as i128) as f64 / self.per_ns) as i64
    }
}

static ORIGIN: OnceLock<(u64, i64)> = OnceLock::new();
/// The last rate measured, as `f64` bits, for the fatal-signal report, which may not compute one.
static PER_NS: AtomicU64 = AtomicU64::new(0);

/// The counter's and the monotonic clock's readings at the process's first ask; measuring the rate needs time past it.
pub fn origin() -> (u64, i64) {
    *ORIGIN.get_or_init(|| (stamp(), mono_ns()))
}

/// The clocks now and the counter's rate over everything since [`origin`]; at least 20 ms of it, waited for once.
pub fn calibrate() -> Calibration {
    if cfg!(not(target_arch = "x86_64")) {
        let (m, r) = (mono_ns(), real_ns());
        return Calibration { stamp: m as u64, mono_ns: m, real_ns: r, per_ns: 1.0 };
    }
    let (s0, m0) = origin();
    if mono_ns() - m0 < 20_000_000 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (s, m, r) = (stamp(), mono_ns(), real_ns());
    let per_ns = (s - s0) as f64 / (m - m0) as f64;
    PER_NS.store(per_ns.to_bits(), Ordering::Relaxed);
    Calibration { stamp: s, mono_ns: m, real_ns: r, per_ns }
}

/// The clocks now at the last rate measured, without waiting or allocating: for a signal handler.
pub fn calibration_now() -> Calibration {
    let per_ns = f64::from_bits(PER_NS.load(Ordering::Relaxed));
    let per_ns = if per_ns > 0.0 { per_ns } else { 1.0 };
    Calibration { stamp: stamp(), mono_ns: mono_ns(), real_ns: real_ns(), per_ns }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_turns_into_wall_time_within_a_millisecond() {
        origin();
        let c = calibrate();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let (s, r) = (stamp(), real_ns());
        let off = (c.real_of(s) - r).abs();
        assert!(off < 1_000_000, "{off} ns off");
        assert!((c.nanos(c.stamp, s) - 30_000_000).abs() < 25_000_000);
    }
}
