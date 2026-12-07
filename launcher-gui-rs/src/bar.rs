//! What a slim progress bar draws, apart from drawing it: the Java window's `BarMotion`, line for line.
//!
//! A measured task moves the bar from empty to full, the fill following the fraction reported through two smoothing
//! stages; an unmeasured wait leaves the bar as it is until it has lasted `MOVING_AFTER_MS` and the fill has caught up,
//! then a part passes along the track. Times are the wall clock's milliseconds.

pub const MOVING_AFTER_MS: i64 = 400;
pub const SMOOTHING_MS: f64 = 160.0;
pub const PASS_MS: i64 = 1400;
pub const NONE: i64 = i64::MIN;
const SETTLED: f64 = 0.0005;

pub struct Motion {
    target: f64,
    eased: f64,
    drawn: f64,
    measuring: bool,
    shown: bool,
    hiding: bool,
    waiting_since: i64,
    moving_since: i64,
    hold_until: i64,
    settled_at: i64,
    stepped: i64,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn clamp(f: f64) -> f64 {
    if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }
}

impl Motion {
    /// A bar shown at `fill` at `now`, settled there, waiting since `waiting_since`.
    pub fn new(fill: f64, waiting_since: i64, now: i64) -> Motion {
        let f = clamp(fill);
        let since = waiting_since.min(now);
        Motion {
            target: f,
            eased: f,
            drawn: f,
            measuring: false,
            shown: true,
            hiding: false,
            waiting_since: since,
            moving_since: NONE,
            hold_until: NONE,
            settled_at: since,
            stepped: now,
        }
    }

    /// A bar drawn not at all until a task or a wait.
    pub fn hidden(now: i64) -> Motion {
        let mut m = Motion::new(0.0, now, now);
        m.waiting_since = NONE;
        m.shown = false;
        m
    }

    /// A measured task begun at `now`: the bar shown, empty, once a pass under way has left.
    pub fn task(&mut self, now: i64) {
        self.step(now);
        if self.moving(now) {
            let passes = (now - self.moving_since + PASS_MS - 1) / PASS_MS;
            self.hold_until = self.moving_since + passes * PASS_MS;
        } else {
            self.moving_since = NONE;
            self.hold_until = NONE;
        }
        self.measuring = true;
        self.shown = true;
        self.hiding = false;
        self.waiting_since = NONE;
        self.target = 0.0;
        self.eased = 0.0;
        self.drawn = 0.0;
        self.settled_at = now;
    }

    /// The task's `fraction` done; less than reported before is ignored.
    pub fn measured(&mut self, fraction: f64) {
        if self.measuring {
            self.target = self.target.max(clamp(fraction));
        }
    }

    /// An unmeasured wait from `now`, the bar shown, unless one is already going on.
    pub fn waiting(&mut self, now: i64) {
        self.step(now);
        if self.measuring || self.waiting_since == NONE {
            self.waiting_since = now;
            self.moving_since = NONE;
        }
        self.hold_until = NONE;
        self.measuring = false;
        self.shown = true;
        self.hiding = false;
    }

    /// The wait under way counted from `now` instead, unless the bar already moves.
    pub fn wait_from(&mut self, now: i64) {
        self.step(now);
        if !self.measuring && self.waiting_since != NONE && self.moving_since == NONE {
            self.waiting_since = now;
        }
    }

    /// Nothing more to show: the bar goes once its fill has caught up.
    pub fn idle(&mut self, now: i64) {
        self.step(now);
        self.measuring = false;
        self.waiting_since = NONE;
        self.moving_since = NONE;
        self.hold_until = NONE;
        self.hiding = true;
    }

    pub fn fill(&mut self, now: i64) -> f64 {
        self.step(now);
        self.drawn
    }

    pub fn shown(&mut self, now: i64) -> bool {
        self.step(now);
        self.shown
    }

    pub fn moving(&mut self, now: i64) -> bool {
        self.step(now);
        now < self.hold_until || !self.measuring && self.moving_since != NONE && now >= self.moving_since
    }

    pub fn pass(&self, now: i64) -> f64 {
        if self.moving_since == NONE {
            0.0
        } else {
            (now - self.moving_since).rem_euclid(PASS_MS) as f64 / PASS_MS as f64
        }
    }

    /// Whether nothing drawn changes from `now` until the next call that changes the bar.
    pub fn still(&mut self, now: i64) -> bool {
        self.step(now);
        if !self.shown {
            return true;
        }
        if self.moving(now) || self.drawn != self.target || self.hiding {
            return false;
        }
        self.measuring || self.waiting_since == NONE
    }

    fn step(&mut self, now: i64) {
        if now <= self.stepped {
            return;
        }
        let from = self.stepped.max(self.hold_until);
        self.stepped = now;
        if now > from {
            let k = 1.0 - (-((now - from) as f64) / SMOOTHING_MS).exp();
            let was = self.drawn == self.target;
            self.eased += (self.target - self.eased) * k;
            self.drawn += (self.eased - self.drawn) * k;
            if self.target - self.drawn < SETTLED {
                self.eased = self.target;
                self.drawn = self.target;
                if !was {
                    self.settled_at = now;
                }
            }
        }
        if self.hiding && self.drawn == self.target {
            self.shown = false;
            self.hiding = false;
        }
        if !self.measuring
            && self.waiting_since != NONE
            && self.moving_since == NONE
            && self.drawn == self.target
            && now >= self.waiting_since + MOVING_AFTER_MS
        {
            self.moving_since = (self.waiting_since + MOVING_AFTER_MS).max(self.settled_at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_moves_after_its_delay_and_is_never_still() {
        let mut m = Motion::new(0.0, 1000, 1000);
        assert!(!m.moving(1000 + MOVING_AFTER_MS - 1));
        assert!(m.moving(1000 + MOVING_AFTER_MS));
        assert!(!m.still(5000));
    }

    #[test]
    fn a_task_settles_on_its_fraction_and_is_then_still() {
        let mut m = Motion::hidden(0);
        assert!(m.still(0));
        m.task(0);
        m.measured(0.5);
        assert!(!m.still(10));
        assert_eq!(m.fill(10_000), 0.5);
        assert!(m.still(10_000));
        m.idle(10_000);
        assert!(!m.shown(10_001));
        assert!(m.still(10_001));
    }
}
