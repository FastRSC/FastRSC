//! `SessionTick`.

use std::cmp::Ordering;
use std::fmt;

use crate::SessionKey;

/// A tick number together with the connection that counted it. Two ticks are comparable only when they come from the
/// same [`SessionKey`]; a tick stored in one session and read in the next is not.
///
/// There is no "no tick" value: a tick that was never recorded is `None`. Every method below takes an `Option` and
/// treats `None` as another session's tick, except [`SessionTick::elapsed_since`], which panics where Java throws.
/// The order is by session, then tick; use [`SessionTick::is_after`] and [`SessionTick::is_before`] for time order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionTick {
    session: SessionKey,
    tick: i32,
}

impl SessionTick {
    pub fn new(session: SessionKey, tick: i32) -> SessionTick {
        SessionTick { session, tick }
    }

    pub fn session(&self) -> &SessionKey {
        &self.session
    }

    pub fn tick(&self) -> i32 {
        self.tick
    }

    pub fn same_session(&self, other: Option<&SessionTick>) -> bool {
        other.is_some_and(|o| self.session == o.session)
    }

    /// Ticks from `earlier` to this one. Panics when `earlier` is none or from another session.
    pub fn elapsed_since(&self, earlier: Option<&SessionTick>) -> i32 {
        match earlier {
            Some(e) if self.same_session(earlier) => self.tick.wrapping_sub(e.tick),
            _ => panic!(
                "cannot measure elapsed ticks across sessions: {self} vs {} \u{2014} convert through TickClock, or use \
                 elapsedSinceOr",
                earlier.map_or_else(|| "null".to_string(), ToString::to_string)
            ),
        }
    }

    /// Ticks from `earlier` to this one, or `fallback` when the two are not comparable.
    pub fn elapsed_since_or(&self, earlier: Option<&SessionTick>, fallback: i32) -> i32 {
        match earlier {
            Some(e) if self.same_session(earlier) => self.tick.wrapping_sub(e.tick),
            _ => fallback,
        }
    }

    /// Ticks from `earlier` to this one, or `i32::MAX` when the two are not comparable, so a tick from an earlier
    /// session reads as long ago.
    pub fn since(&self, earlier: Option<&SessionTick>) -> i32 {
        self.elapsed_since_or(earlier, i32::MAX)
    }

    pub fn plus(&self, ticks: i32) -> SessionTick {
        SessionTick::new(self.session.clone(), self.tick.wrapping_add(ticks))
    }

    /// Whether this is strictly later than `other`; false when they are not comparable.
    pub fn is_after(&self, other: Option<&SessionTick>) -> bool {
        other.is_some_and(|o| self.same_session(other) && self.tick > o.tick)
    }

    /// Whether this is strictly earlier than `other`; false when they are not comparable.
    pub fn is_before(&self, other: Option<&SessionTick>) -> bool {
        other.is_some_and(|o| self.same_session(other) && self.tick < o.tick)
    }
}

impl Ord for SessionTick {
    fn cmp(&self, o: &SessionTick) -> Ordering {
        self.session.cmp(&o.session).then(self.tick.cmp(&o.tick))
    }
}

impl PartialOrd for SessionTick {
    fn partial_cmp(&self, o: &SessionTick) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for SessionTick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.session, self.tick)
    }
}
