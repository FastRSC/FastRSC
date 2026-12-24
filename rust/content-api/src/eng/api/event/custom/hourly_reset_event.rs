//! `HourlyResetEvent` (event/custom/HourlyResetEvent.java), which this server does not support: `want_reset_event` is
//! refused at a live boot and `::resetevent` before its plugin runs, so none is ever made.

use crate::api::event::custom::hourly_reset_event::HourlyResetEvent;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::fault::{Fault, Result};

/// HourlyResetEvent.java:24-31: the hourly event's minute check, then the refusal.
pub fn hourly_reset_event_new(cx: &Cx, _world: World, _life_time: i32, minute: i32) -> Result<HourlyResetEvent> {
    if !(0..=60).contains(&minute) {
        crate::eng::world(cx, |w| {
            w.log("HourlyEvent is trying to create a minute offset that does not lie within an hour.")
        });
    }
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "::resetevent, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}
