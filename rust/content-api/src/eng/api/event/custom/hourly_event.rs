//! `HourlyEvent` (event/custom/HourlyEvent.java): a world event every second that acts once an hour, at `minute`
//! past, by the world's wall time in whole seconds. Its subclasses' actions are [`Action`]'s.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::cx::Cx;
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, FacadeRun, Run};
use crate::eng::world;
use crate::fault::Result;
use crate::handle::{Handle, HandleType};
use std::cell::Cell;
use std::rc::Rc;

/// What a subclass does each hour (`action`).
pub(crate) trait Action: 'static {
    /// `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    /// The class's simple name.
    fn rng_name(&self) -> &'static str;
    fn action(&self, cx: &Cx) -> Result<()>;
}

/// An `HourlyEvent`'s fields.
pub(crate) struct Hourly<A: Action> {
    life_time: i32,
    started: i64,
    timestamp: Cell<i64>,
    minute: i32,
    pub(crate) action: A,
}

/// `(long) (getWorld().wallTime() / 1000D)`.
fn now(cx: &Cx) -> i64 {
    (world(cx, |w| w.wall_time()) as f64 / 1000.0) as i64
}

/// `new HourlyEvent(world, lifeTime, minute, descriptor)` (HourlyEvent.java:25-38): a `DelayedEvent` of no owner,
/// every 1000 ms, whose first action is due at the next `minute` past the hour, or at once in the minute itself, since
/// the start is set an hour back from it.
pub(crate) fn new<F: HandleType + 'static, A: Action>(
    cx: &Cx,
    life_time: i32,
    minute: i32,
    descriptor: &str,
    action: A,
) -> Result<F> {
    let now = now(cx);
    if !(0..=60).contains(&minute) {
        world(cx, |w| w.log("HourlyEvent is trying to create a minute offset that does not lie within an hour."));
    }
    let current_minute = ((now % 3600) as f64 / 60.0) as i32 as i16;
    let current_second = (now % 60) as i16;
    let started = now
        - i64::from(i32::from(current_minute) * 60)
        - i64::from(60i32.wrapping_sub(minute).wrapping_mul(60))
        - i64::from(current_second)
        + if i32::from(current_minute) > minute { 3600 } else { 0 };
    let run = Rc::new(Hourly { life_time, started, timestamp: Cell::new(started), minute, action });
    delayed_event::new(cx, None, 1000, descriptor, DuplicationStrategy::ALLOW_MULTIPLE, Run::Facade(run))
}

/// The fields of `this`, an hourly event of action `A`.
pub(crate) fn of<A: Action>(cx: &Cx, this: Handle) -> Result<Rc<Hourly<A>>> {
    event::facade::<Hourly<A>>(cx, this)
}

impl<A: Action> Hourly<A> {
    /// `getLifeTimeLeft` (HourlyEvent.java:52-54).
    pub(crate) fn life_time_left(&self) -> i64 {
        i64::from(self.life_time) - self.elapsed_hours()
    }

    /// `getElapsedHours` (HourlyEvent.java:56-58).
    pub(crate) fn elapsed_hours(&self) -> i64 {
        (self.timestamp.get() - self.started) / 3600
    }

    pub(crate) fn life_time(&self) -> i32 {
        self.life_time
    }

    pub(crate) fn minute(&self) -> i32 {
        self.minute
    }
}

impl<A: Action> FacadeRun for Hourly<A> {
    fn java_class(&self) -> &'static str {
        self.action.java_class()
    }

    fn rng_name(&self) -> &'static str {
        self.action.rng_name()
    }

    /// `run` (HourlyEvent.java:40-50).
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        if now(cx) - self.timestamp.get() < 3600 {
            return Ok(());
        }
        self.timestamp.set(self.timestamp.get() + 3600);
        self.action.action(cx)?;
        if self.life_time_left() <= 0 {
            event::stop(cx, this)?;
        }
        Ok(())
    }
}
