//! The live tick driver.

use crate::fault::Fault;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the driver runs on the game thread.
pub trait Ticks {
    /// One tick, the tick count advanced after it, whatever it threw; `due_nanos` is when it was due on the
    /// driver's clock, the anchor a tick's length on, so how late it starts is its start less that.
    fn tick(&mut self, due_nanos: i64);

    /// The count moved past `ticks` ticks that never run.
    fn skip(&mut self, ticks: i64);

    fn current_tick(&mut self) -> i64;

    /// Tick `tick`, which ran for `duration_nanos`, was late: the next one started `slip_nanos` after it was due.
    fn late(&mut self, _tick: i64, _slip_nanos: i64, _duration_nanos: i64) {}
}

/// The live tick driver, upstream's `Server.run` (Server.java:694-787) on the monotonic clock. Upstream polls it
/// every 10 ms (:344), so a tick starts up to 10 ms after it is due; here a thread sleeps until the instant the next
/// tick is due, a tick's length after the last one's anchor, and runs it then, or at once when it is already due.
/// Only where within the wall clock a tick starts moves. A server behind by whole ticks after a tick skips them, its
/// tick count and game time jumping past them unrun (monitorTickPerformance and advanceTicks, :938-963, :1167-1169;
/// audit-randomness-and-time §3). The clock only schedules: game decisions read the tick count and the game time
/// derived from it.
///
/// The driver has no thread of its own: its host runs [`LiveTicks::drive`] on one, and stops it through
/// [`LiveTicks::stopper`].
pub struct LiveTicks<T: Ticks> {
    ticks: T,
    nano_clock: Box<dyn FnMut() -> i64 + Send>,
    game_tick_ms: i64,
    game_tick_ns: i64,
    log: Box<dyn FnMut(&str) + Send>,
    last_tick_timestamp: i64,
    time_late: i64,
    /// The last tick run and how long it ran, for the next one's start to judge; -1 before the first.
    last_tick: i64,
    last_duration_ns: i64,
    stopped: Arc<AtomicBool>,
}

impl<T: Ticks> LiveTicks<T> {
    /// Anchored where it starts, as upstream's is (Server.java:574).
    pub fn new(
        ticks: T,
        mut nano_clock: Box<dyn FnMut() -> i64 + Send>,
        game_tick_ms: i32,
        log: Box<dyn FnMut(&str) + Send>,
    ) -> LiveTicks<T> {
        let last_tick_timestamp = nano_clock();
        LiveTicks {
            ticks,
            nano_clock,
            game_tick_ms: i64::from(game_tick_ms),
            game_tick_ns: i64::from(game_tick_ms) * 1_000_000,
            log,
            last_tick_timestamp,
            time_late: 0,
            last_tick: -1,
            last_duration_ns: 0,
            stopped: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Anchored at the first instant from its start that is `slot` `slots`ths of a tick on from a whole number of
    /// ticks on the clock, so that the worlds of one process given slots `0..slots-1` start their ticks evenly apart
    /// and not on top of one another, whenever each booted. The first tick still comes no sooner than a tick's
    /// length after the start; which instant within the tick a world's ticks fall on no player can see.
    pub fn in_slot(
        ticks: T,
        nano_clock: Box<dyn FnMut() -> i64 + Send>,
        game_tick_ms: i32,
        slot: i32,
        slots: i32,
        log: Box<dyn FnMut(&str) + Send>,
    ) -> Result<LiveTicks<T>, Fault> {
        let mut t = LiveTicks::new(ticks, nano_clock, game_tick_ms, log);
        if slots < 1 || slot < 0 || slot >= slots {
            return Err(Fault::illegal_argument(format!("slot {slot} of {slots}")));
        }
        let phase = t.game_tick_ns.wrapping_mul(i64::from(slot)) / i64::from(slots);
        t.last_tick_timestamp =
            t.last_tick_timestamp.wrapping_add(phase.wrapping_sub(t.last_tick_timestamp).rem_euclid(t.game_tick_ns));
        Ok(t)
    }

    /// Set to end [`LiveTicks::drive`]; its setter then wakes the driver's thread from its park.
    pub fn stopper(&self) -> Arc<AtomicBool> {
        self.stopped.clone()
    }

    pub fn ticks(&mut self) -> &mut T {
        &mut self.ticks
    }

    /// Until stopped: parks for the time left to the next tick's due instant, reading the clock again on waking,
    /// since a park may end early; runs the tick once the clock reaches it.
    pub fn drive(&mut self, mut park_nanos: impl FnMut(i64)) {
        while !self.stopped.load(Ordering::SeqCst) {
            let wait = self.last_tick_timestamp.wrapping_add(self.game_tick_ns).wrapping_sub((self.nano_clock)());
            if wait > 0 {
                park_nanos(wait);
            } else {
                self.run();
            }
        }
    }

    /// One pass of upstream's loop (Server.java:699-701, :762-770): a tick when one is due.
    pub fn run(&mut self) {
        self.time_late = (self.nano_clock)().wrapping_sub(self.last_tick_timestamp);
        if self.time_late < self.game_tick_ns {
            return;
        }
        self.time_late -= self.game_tick_ns;
        if self.last_tick >= 0 && self.time_late.wrapping_mul(10) > self.game_tick_ns {
            (self.log)(&format!(
                "Tick {} is late: slip {}ms, took {}ms",
                self.last_tick,
                self.time_late / 1_000_000,
                self.last_duration_ns / 1_000_000
            ));
            self.ticks.late(self.last_tick, self.time_late, self.last_duration_ns);
        }
        let current_tick = self.ticks.current_tick();
        let start = (self.nano_clock)();
        self.ticks.tick(self.last_tick_timestamp.wrapping_add(self.game_tick_ns));
        let duration = (self.nano_clock)().wrapping_sub(start);
        self.last_tick = current_tick;
        self.last_duration_ns = duration;
        self.monitor_tick_performance(current_tick);
        self.last_tick_timestamp = self.last_tick_timestamp.wrapping_add(self.game_tick_ns);
    }

    /// `monitorTickPerformance` (Server.java:938-963): whole ticks behind, as measured before the tick, skipped.
    /// Upstream also logs every tick longer than a tick's length; here a tick is late, logged at the next one's
    /// start in [`LiveTicks::run`], only when that start slips past its due instant by more than a tenth of a tick,
    /// so that a tick a little over, after which the next still starts on time, is not.
    fn monitor_tick_performance(&mut self, current_tick: i64) {
        let ticks_late = (self.time_late / 1_000_000) / self.game_tick_ms;
        if ticks_late >= 1 {
            self.last_tick_timestamp =
                self.last_tick_timestamp.wrapping_add(ticks_late.wrapping_mul(self.game_tick_ns));
            self.ticks.skip(ticks_late);
            (self.log)(&format!(
                "Tick {} {}ms behind. Skipping {}",
                current_tick,
                self.time_late / 1_000_000,
                ticks_late
            ));
        }
    }
}
