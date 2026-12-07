//! When a world's next tick reads its input, seen from this side of a link (docs/bot-transport.md §3.7).
//!
//! A world ticks on a fixed grid: its driver starts tick `k` at its anchor plus `k` periods, a tick that ran long followed
//! by one that starts sooner, whole ticks behind skipped, never a new anchor. The tick reads what has reached the world
//! when it starts, and the world sends its BATCH once its update phase has flushed, a few milliseconds into the tick. So
//! the earliest batches of a world arrive the way down and a little after the grid's instants; a late batch is a long
//! tick, and moves nothing. A frame for a tick leaves a round trip and that little before its batch would arrive.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many of a world's latest tick batches place its grid.
pub const WINDOW: usize = 32;
/// Tick batches seen before the grid is trusted.
pub const MIN_SAMPLES: usize = 4;
/// Running tick batches earlier than the grid that move it earlier.
pub const SHIFT: usize = 3;
/// The least held back besides the batches' spread: the time from a tick's start to its batch, which no arrival shows,
/// and the way growing while a frame is held. A quarter of the period where that is more.
pub const MARGIN: Duration = Duration::from_millis(20);
/// A batch this much earlier than the window's earliest is still the tick's whose instant follows.
const EARLY: Duration = Duration::from_millis(3);

/// One world's tick grid, from its tick batches' arrivals.
pub struct TickGrid {
    period: i64,
    origin: Instant,
    /// The latest tick batches' arrivals, as nanoseconds from `origin`.
    arrivals: VecDeque<i64>,
    /// An arrival instant of the grid's, nanoseconds from `origin`.
    anchor: Option<i64>,
    /// How far the typical batch lies after the grid, at most a quarter period.
    spread: i64,
    /// The grid instant of the latest tick whose batch came.
    seen: Option<i64>,
}

fn ns(d: Duration) -> i64 {
    d.as_nanos().min(i64::MAX as u128) as i64
}

/// `x` folded into `[-p/8, 7p/8)`: a batch up to an eighth of a period early, else late by up to most of one. The grid
/// never moves while the world runs, so an earlier batch is the latency changing, a later one a long tick.
fn fold(x: i64, p: i64) -> i64 {
    (x + p / 8).rem_euclid(p) - p / 8
}

impl TickGrid {
    pub fn new(period: Duration, origin: Instant) -> TickGrid {
        TickGrid {
            period: ns(period).max(1_000_000),
            origin,
            arrivals: VecDeque::with_capacity(WINDOW),
            anchor: None,
            spread: 0,
            seen: None,
        }
    }

    pub fn period(&self) -> Duration {
        Duration::from_nanos(self.period as u64)
    }

    pub fn margin(&self) -> Duration {
        std::cmp::max(MARGIN, self.period() / 4)
    }

    fn at(&self, t: Instant) -> i64 {
        if t >= self.origin { ns(t - self.origin) } else { -ns(self.origin - t) }
    }

    fn instant(&self, x: i64) -> Instant {
        if x >= 0 {
            self.origin + Duration::from_nanos(x as u64)
        } else {
            self.origin.checked_sub(Duration::from_nanos((-x) as u64)).unwrap_or(self.origin)
        }
    }

    /// A tick batch came at `arrival`.
    pub fn observe(&mut self, arrival: Instant) {
        let x = self.at(arrival);
        if self.arrivals.len() == WINDOW {
            self.arrivals.pop_front();
        }
        self.arrivals.push_back(x);
        let p = self.period;
        let reference = self.anchor.unwrap_or(x);
        let r: Vec<i64> = self.arrivals.iter().map(|f| fold(f - reference, p)).collect();
        let mut sorted = r.clone();
        sorted.sort_unstable();
        // Placed by the second earliest of the first few. Then batches earlier than the grid move it only when the last
        // few all are (a tick that ran nearly a whole period folds to early, and the next one is on time), later only
        // once every batch in the window lies later.
        let shift = if self.arrivals.len() <= MIN_SAMPLES {
            sorted[std::cmp::min(1, sorted.len() - 1)]
        } else if r[r.len() - SHIFT..].iter().all(|v| *v < 0) {
            *r[r.len() - SHIFT..].iter().max().expect("some")
        } else if sorted[0] > 0 {
            sorted[0]
        } else {
            0
        };
        let anchor = reference + shift;
        self.anchor = Some(anchor);
        self.spread = (sorted[sorted.len() / 2] - shift).clamp(0, p / 4);
        // The batch's tick: the next after the last seen, it as early as the window's earliest; a tick further on only
        // when it is past that one's instant, so a tick that ran nearly a whole period is its own.
        let below = (shift - sorted[0]).max(0);
        let near = (x - anchor + below + ns(EARLY)).div_euclid(p);
        let k = match self.seen {
            Some(seen) => {
                let next = (seen - anchor + p / 2).div_euclid(p) + 1;
                if near <= next { near } else { std::cmp::max(next, (x - anchor).div_euclid(p)) }
            }
            None => near,
        };
        let point = anchor + k * p;
        if self.seen.map(|s| point > s + p / 2).unwrap_or(true) {
            self.seen = Some(point);
        }
    }

    pub fn trusted(&self) -> bool {
        self.arrivals.len() >= MIN_SAMPLES
    }

    /// The arrival instant on the grid of the next tick whose batch has not come; None until the grid is trusted.
    pub fn next_flush(&self) -> Option<i64> {
        if !self.trusted() {
            return None;
        }
        let (anchor, seen) = (self.anchor?, self.seen?);
        let p = self.period;
        let k = (seen - anchor + p / 2).div_euclid(p) + 1;
        Some(anchor + k * p)
    }

    /// The last instant frames held now may leave and still reach the world before the next tick whose batch has not
    /// come starts: its batch's arrival, less the batches' spread, a tick's run up to its flush (the margin) and the
    /// round trip `rtt`. Past it, until that tick's batch comes, frames go at once. None until the grid is trusted.
    pub fn send_by(&self, rtt: Duration) -> Option<Instant> {
        let next = self.next_flush()?;
        Some(self.instant(next - self.spread - ns(self.margin()) - ns(rtt)))
    }
}

/// How long a link's round trips bound the next.
pub const MEMORY: Duration = Duration::from_secs(32);

/// A link's round trip: smoothed as TCP smooths it (RFC 6298), its first measure provisional until a PING's answer, and
/// the shortest and longest measured in each second of the last `MEMORY`.
#[derive(Default, Clone, Debug)]
pub struct RoundTrip {
    srtt: Option<Duration>,
    var: Duration,
    provisional: bool,
    origin: Option<Instant>,
    /// Each second's shortest and longest, by its number from `origin`.
    seconds: VecDeque<(u64, Duration, Duration)>,
}

impl RoundTrip {
    /// A round trip measured by a PING's PONG now.
    pub fn sample(&mut self, r: Duration) {
        self.sample_at(Instant::now(), r);
    }

    /// A round trip measured by a PING's PONG that came at `at`.
    pub fn sample_at(&mut self, at: Instant, r: Duration) {
        let origin = *self.origin.get_or_insert(at);
        let second = at.saturating_duration_since(origin).as_secs();
        match self.seconds.back_mut() {
            Some((s, lo, hi)) if *s == second => {
                *lo = std::cmp::min(*lo, r);
                *hi = std::cmp::max(*hi, r);
            }
            _ => self.seconds.push_back((second, r, r)),
        }
        while self.seconds.front().is_some_and(|(s, _, _)| s + MEMORY.as_secs() <= second) {
            self.seconds.pop_front();
        }
        self.measured(r);
    }

    fn measured(&mut self, r: Duration) {
        match self.srtt {
            Some(s) if !self.provisional => {
                let diff = if s > r { s - r } else { r - s };
                self.var = self.var * 3 / 4 + diff / 4;
                self.srtt = Some(s * 7 / 8 + r / 8);
            }
            _ => {
                self.srtt = Some(r);
                self.var = r / 4;
                self.provisional = false;
            }
        }
    }

    /// The HELLO's answer: an upper bound, the server's session check in it, until a PONG comes.
    pub fn handshake(&mut self, r: Duration) {
        if self.srtt.is_none() {
            self.measured(r);
            self.provisional = true;
        }
    }

    /// What a frame's way to the world and its tick's batch's way back may take: the longest measured in the last
    /// `MEMORY`, and at least the smoothed round trip plus twice its variation.
    pub fn round_trip(&self) -> Duration {
        let smoothed = match self.srtt {
            Some(s) => s + self.var * 2,
            None => Duration::ZERO,
        };
        self.seconds.iter().map(|(_, _, hi)| *hi).fold(smoothed, std::cmp::max)
    }

    /// Whether the round trips of the last `MEMORY` differ by more than an eighth of `period`: a way that stalls or
    /// swings so while a frame is held makes it miss a tick it would have made sent at once, so nothing is held. A PONG
    /// catches a stall part of the way through, so a fraction of the margin is evidence enough.
    pub fn unsteady(&self, period: Duration) -> bool {
        let lo = self.seconds.iter().map(|(_, lo, _)| *lo).min();
        let hi = self.seconds.iter().map(|(_, _, hi)| *hi).max();
        match (lo, hi) {
            (Some(lo), Some(hi)) => hi - lo > period / 8,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Duration = Duration::from_millis(640);
    const OWD: Duration = Duration::from_millis(20);
    const RTT: Duration = Duration::from_millis(40);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// A world whose tick `k` starts at `t0 + k P`, its batch arriving `d` into it plus the way down.
    struct World {
        t0: Instant,
        grid: TickGrid,
    }

    impl World {
        fn new() -> World {
            let t0 = Instant::now() + ms(10_000);
            World { t0, grid: TickGrid::new(P, t0) }
        }
        fn start(&self, k: u64) -> Instant {
            self.t0 + P * k as u32
        }
        fn batch(&mut self, k: u64, d: Duration, owd: Duration) {
            let at = self.start(k) + d + owd;
            self.grid.observe(at);
        }
        /// When frames must leave for tick `k`'s start, as the grid says, against when they may.
        fn slack(&self, k: u64) -> i64 {
            let by = self.grid.send_by(RTT).expect("trusted");
            let latest = self.start(k) - OWD;
            ns(latest.saturating_duration_since(by)) - ns(by.saturating_duration_since(latest))
        }
    }

    #[test]
    fn steady_ticks_place_the_deadline_before_the_next_start_by_the_margin() {
        let mut w = World::new();
        for k in 0..3 {
            w.batch(k, ms(6), OWD);
            assert!(w.grid.send_by(RTT).is_none(), "not trusted after {} batches", k + 1);
        }
        for k in 3..40 {
            w.batch(k, ms(6), OWD);
            let s = w.slack(k + 1);
            assert!(s > 0 && s <= ns(w.grid.margin()), "tick {}: {} ns early", k + 1, s);
        }
    }

    #[test]
    fn jitter_keeps_the_deadline_before_every_start() {
        let mut w = World::new();
        let mut seed = 7u64;
        for k in 0..200 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let d = ms(2 + (seed >> 33) % 18);
            let owd = OWD + ms((seed >> 20) % 4);
            w.batch(k, d, owd);
            if w.grid.trusted() {
                assert!(w.slack(k + 1) > 0, "tick {}: late", k + 1);
            }
        }
    }

    #[test]
    fn a_lagging_tick_then_its_catch_up_never_moves_the_deadline_later() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(5), OWD);
        }
        let before = w.slack(20);
        // Tick 20 runs 400 ms; tick 21 starts on its grid instant all the same.
        w.batch(20, ms(400), OWD);
        assert_eq!(w.grid.next_flush(), Some(ns(P * 21) + ns(ms(25))), "the lagging batch is tick 20's");
        assert_eq!(w.slack(21), before, "the deadline for tick 21 as for any tick");
        w.batch(21, ms(5), OWD);
        assert_eq!(w.slack(22), before);
        // A tick so long that the next one's start passed: its batch counts for that one.
        w.batch(22, ms(700), OWD);
        assert_eq!(w.slack(24), before, "tick 23's input was read before tick 22's batch came");
    }

    #[test]
    fn a_missing_batch_sends_at_once_until_the_next_comes() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(5), OWD);
        }
        // Tick 20's batch never comes: its deadline passes and stays the one to meet, so frames go at once.
        let by = w.grid.send_by(RTT).unwrap();
        assert!(by < w.start(20));
        w.batch(21, ms(5), OWD);
        assert!(w.slack(22) > 0);
        assert!(w.grid.send_by(RTT).unwrap() > w.start(21));
    }

    #[test]
    fn one_early_batch_of_no_tick_moves_nothing() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(30), OWD);
        }
        let steady = w.slack(20);
        // A login's answer between ticks, early in the tick: counted among the window's batches all the same.
        w.grid.observe(w.start(20) - ms(200) + OWD);
        assert_eq!(w.slack(20), steady);
        w.batch(20, ms(30), OWD);
        assert_eq!(w.slack(21), steady);
    }

    #[test]
    fn a_shift_earlier_is_followed_within_three_ticks() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(30), OWD);
        }
        let steady = w.slack(20);
        for k in 20..22 {
            w.batch(k, ms(5), OWD);
            assert!(w.slack(k + 1) >= steady, "tick {}: later than before", k + 1);
        }
        w.batch(22, ms(5), OWD);
        assert!(w.slack(23) >= steady + ns(ms(25)), "followed: {} against {}", w.slack(23), steady);
    }

    #[test]
    fn ticks_that_ran_most_of_a_period_do_not_drag_the_grid_earlier() {
        let mut w = World::new();
        for k in 0..40 {
            // Ticks of 500 ms, three running, and two so long their batches fold to before the next tick's.
            let d = match k {
                20..=22 | 25 => ms(500),
                30 | 33 => ms(620),
                _ => ms(5),
            };
            w.batch(k, d, OWD);
        }
        let steady = w.slack(40);
        w.batch(40, ms(600), OWD);
        assert_eq!(w.grid.next_flush(), Some(ns(P * 41) + ns(ms(25))), "the 600 ms tick's batch is tick 40's");
        assert_eq!(w.slack(41), steady);
    }

    #[test]
    fn a_shift_later_is_followed_only_once_the_window_has_passed() {
        let mut w = World::new();
        for k in 0..40 {
            w.batch(k, ms(5), OWD);
        }
        let steady = w.slack(40);
        for k in 40..40 + WINDOW as u64 - 1 {
            w.batch(k, ms(25), OWD);
            assert!(w.slack(k + 1) >= steady, "tick {}: later than before", k + 1);
        }
        let k = 40 + WINDOW as u64 - 1;
        w.batch(k, ms(25), OWD);
        assert_eq!(w.slack(k + 1), steady - ns(ms(20)));
    }

    #[test]
    fn a_longer_round_trip_moves_the_deadline_earlier_at_once_and_a_shorter_one_no_later_than_it_may() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(5), OWD);
        }
        let a = w.grid.send_by(RTT).unwrap();
        // The way grew 30 ms each way: the batches come later, which moves the grid not at all, and the round trip
        // measured longer moves the deadline earlier.
        for k in 20..24 {
            w.batch(k, ms(5), OWD + ms(30));
        }
        assert_eq!(w.grid.send_by(RTT + ms(60)).unwrap(), a + P * 4 - ms(60));
        // Back to 20 ms, then 10: the batches come sooner, followed once three have.
        for k in 24..40 {
            w.batch(k, ms(5), OWD);
        }
        let b = w.grid.send_by(RTT).unwrap();
        for k in 40..43 {
            w.batch(k, ms(5), OWD - ms(10));
        }
        // The grid 10 ms earlier, the window's batches 10 ms more above it until it has passed, the round trip 20 ms
        // shorter.
        assert_eq!(w.grid.send_by(RTT - ms(20)).unwrap(), b + P * 3);
        assert!(w.slack(43) > 0);
    }

    #[test]
    fn the_round_trip_is_smoothed_and_its_handshake_measure_is_provisional() {
        let mut r = RoundTrip::default();
        assert_eq!(r.round_trip(), Duration::ZERO);
        r.handshake(ms(80));
        assert_eq!(r.round_trip(), ms(120));
        let t = Instant::now();
        r.sample_at(t, ms(40));
        assert_eq!(r.round_trip(), ms(60), "the first PONG replaces the handshake's");
        for i in 1..=50u32 {
            r.sample_at(t + MEMORY + ms(100) * i, ms(40));
        }
        assert!(r.round_trip() < ms(41));
        r.sample_at(t + MEMORY * 2, ms(200));
        assert!(r.round_trip() > ms(120), "a jump is followed at once through the variation: {:?}", r.round_trip());
    }

    #[test]
    fn a_stall_in_the_last_half_minute_holds_nothing_until_forgotten() {
        let t = Instant::now();
        let mut r = RoundTrip::default();
        for i in 0..40u32 {
            r.sample_at(t + ms(250) * i, ms(40));
        }
        assert!(r.round_trip() < ms(41));
        assert!(!r.unsteady(P));
        // One PONG behind a 500 ms stall, at 10 s, then a PONG every 100 ms: however many, the stall is remembered.
        r.sample_at(t + ms(10_000), ms(540));
        for i in 1..=300u32 {
            r.sample_at(t + ms(10_000) + ms(100) * i, ms(40));
            assert!(r.unsteady(P), "still within the memory");
            assert_eq!(r.round_trip(), ms(540));
        }
        r.sample_at(t + ms(10_000) + MEMORY, ms(40));
        assert!(!r.unsteady(P));
        assert!(r.round_trip() < ms(41), "forgotten: {:?}", r.round_trip());
    }

    #[test]
    fn a_way_that_swings_by_more_than_an_eighth_of_a_period_holds_nothing() {
        let t = Instant::now();
        let mut r = RoundTrip::default();
        for i in 0..64u64 {
            r.sample_at(t + ms(300) * i as u32, ms(100 + (i * 37) % 61));
        }
        assert!(!r.unsteady(P), "swings of 60 ms at 640 ms");
        assert!(r.unsteady(Duration::from_millis(430)), "swings of 60 ms at 430 ms");
    }

    #[test]
    fn under_a_jittery_way_up_a_held_frame_still_reaches_its_tick() {
        let mut w = World::new();
        let mut r = RoundTrip::default();
        let mut seed = 3u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            seed >> 33
        };
        // Both ways 80 ms, give or take 40.
        for k in 0..60u64 {
            let down = ms(40 + next() % 81);
            let up = ms(40 + next() % 81);
            w.batch(k, ms(2 + next() % 10), down);
            r.sample_at(w.start(k), up + ms(40 + next() % 81));
            if k >= 16 {
                let by = w.grid.send_by(r.round_trip()).unwrap();
                assert!(by + ms(120) <= w.start(k + 1), "tick {}: held past what the slowest way up allows", k + 1);
            }
        }
    }

    #[test]
    fn a_round_trip_that_leaves_no_hold_sends_at_once() {
        let mut w = World::new();
        for k in 0..20 {
            w.batch(k, ms(5), OWD);
        }
        // A way that took most of a period: the deadline for the next tick is before its batch's predecessor came.
        let by = w.grid.send_by(ms(600)).unwrap();
        assert!(by < w.start(19) + ms(25), "{:?} against {:?}", by, w.start(19));
    }
}
