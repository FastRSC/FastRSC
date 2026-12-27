//! What a self-hosted bot whose seat went does next, by the hosted bots' rule (`fastrsc_engine_link::hold`, docs/
//! hosted-engine.md §12.5): it stops for good only where its script, its owner or the game ended it (its own logout,
//! its script's end or throw, its owner's Stop, a ban, a kick). The server's trouble and what passes (a lost link, a
//! restart, a time-out, a refusal of the moment, the online limit) it waits out and logs in again, after the waits the
//! hosted engine's hub gives its own (`fastrsc_engine_link::waits`): a few ticks, twice as long each try to a cap, each
//! drawn between half and the whole. An idle logout waits the world's idle period (its `idle_timer`, which the channel's
//! RULES tells), twice as long for each in a row to four hours, the run broken by a stay of twice the idle period
//! (`idle_wait_ms`, `idle_logouts`). A full world holds
//! the OPEN itself, in the server's queue, and the engine waits for its answer with no wait of its own.

use crate::fleet::Parked;
use crate::link::{END_CLOSED, END_REFUSED, STATE_STOPPED};
use fastrsc_engine_link::waits::{AGAIN_FIRST, AGAIN_MOST, LIMIT_FIRST, LIMIT_MOST, backoff};
use fastrsc_engine_link::{Hold, hold, idle_logouts, idle_wait_ms};
use std::time::Duration;

/// A world's `idle_timer` where no RULES told it: the authentic worlds' own, five minutes.
pub const IDLE_MS: i64 = 300_000;

/// What a parked bot does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Stops for good, why.
    Stop(String),
    /// Logs in again after this long, its script and variables kept.
    After(Duration),
}

/// A bot's tries since it was last in the world, and its idle logouts in a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tries {
    pub again: u32,
    pub limit: u32,
    pub idle: i32,
}

impl Tries {
    /// In the world again: the tries of the moment start over. The idle run goes on, broken only by a long stay.
    pub fn entered(&mut self) {
        self.again = 0;
        self.limit = 0;
    }

    /// What bot `seed` does, parked for `why` after a stay of `stayed_ms` in its world (0 where it never got in), on a
    /// world of `tick_ms` ticks and an `idle_timer` of `idle_ms`.
    pub fn next(&mut self, why: Parked, seed: i64, stayed_ms: i64, tick_ms: u32, idle_ms: i64) -> Next {
        let held = match why {
            Parked::Closed(code) => hold(STATE_STOPPED, END_CLOSED, code, ""),
            Parked::Refused(code) => hold(STATE_STOPPED, END_REFUSED, code, ""),
        };
        let ticks = |n: i32| Duration::from_millis(n as u64 * u64::from(tick_ms));
        match held {
            None => Next::Stop(why.to_string()),
            Some(Hold::Idle) => {
                self.idle = idle_logouts(self.idle, stayed_ms, idle_ms);
                Next::After(Duration::from_millis(idle_wait_ms(idle_ms, self.idle) as u64))
            }
            Some(Hold::Limit | Hold::Full) => {
                self.limit += 1;
                Next::After(ticks(backoff(seed, self.limit - 1, LIMIT_FIRST, LIMIT_MOST)))
            }
            Some(Hold::Again) => {
                self.again += 1;
                Next::After(ticks(backoff(seed, self.again - 1, AGAIN_FIRST, AGAIN_MOST)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{CLOSED_BANNED, CLOSED_CONNECTION_LOST, CLOSED_IDLE, CLOSED_KICKED, CLOSED_LOGOUT};

    const TICK: u32 = 640;

    #[test]
    fn its_own_logout_a_kick_and_a_ban_stop_a_bot_for_good() {
        let mut t = Tries::default();
        for why in [
            Parked::Closed(CLOSED_LOGOUT),
            Parked::Closed(CLOSED_KICKED),
            Parked::Closed(CLOSED_BANNED),
            Parked::Refused(11),
            Parked::Refused(12),
        ] {
            assert!(matches!(t.next(why, 1, 0, TICK, IDLE_MS), Next::Stop(_)), "{why:?}");
        }
    }

    #[test]
    fn a_lost_link_or_a_refusal_of_the_moment_waits_a_few_ticks_twice_as_long_each_try_to_a_cap() {
        let mut t = Tries::default();
        let waits: Vec<Duration> = (0..10)
            .map(|_| match t.next(Parked::Closed(CLOSED_CONNECTION_LOST), 7, 0, TICK, IDLE_MS) {
                Next::After(d) => d,
                n => panic!("{n:?}"),
            })
            .collect();
        let tick = Duration::from_millis(u64::from(TICK));
        for (k, w) in waits.iter().enumerate() {
            let whole = tick * (AGAIN_FIRST << k).min(AGAIN_MOST) as u32;
            assert!(*w >= whole / 2 && *w <= whole, "try {k}: {w:?} of {whole:?}");
        }
        assert!(waits[9] >= tick * AGAIN_MOST as u32 / 2, "capped");
        t.entered();
        let Next::After(d) = t.next(Parked::Refused(3), 7, 0, TICK, IDLE_MS) else { panic!() };
        assert!(d <= tick * AGAIN_FIRST as u32, "in the world again, the tries start over: {d:?}");
        let Next::After(d) = t.next(Parked::Refused(6), 7, 0, TICK, IDLE_MS) else { panic!() };
        assert!(d >= tick * LIMIT_FIRST as u32 / 2 && d <= tick * LIMIT_FIRST as u32, "the online limit's: {d:?}");
    }

    /// A world's `idle_timer` other than the authentic one, as its RULES told it.
    const IDLE: i64 = 90_000;

    #[test]
    fn an_idle_logout_waits_the_worlds_idle_period_doubling_in_a_row_until_a_long_stay() {
        let mut t = Tries::default();
        let mut idle = |stayed| match t.next(Parked::Closed(CLOSED_IDLE), 1, stayed, TICK, IDLE) {
            Next::After(d) => d.as_millis() as i64,
            n => panic!("{n:?}"),
        };
        assert_eq!(idle(IDLE), IDLE);
        assert_eq!(idle(IDLE), 2 * IDLE);
        assert_eq!(idle(IDLE), 4 * IDLE);
        assert_eq!(idle(2 * IDLE), IDLE, "a stay of twice the idle period breaks the run");
        for _ in 0..10 {
            idle(0);
        }
        assert_eq!(idle(0), fastrsc_engine_link::IDLE_MOST_MS, "four hours at most");
    }
}
