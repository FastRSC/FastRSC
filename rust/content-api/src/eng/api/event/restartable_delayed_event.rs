//! `RestartableDelayedEvent` (event/RestartableDelayedEvent.java): a delayed event whose class says how it starts over.

use crate::api::event::restartable_delayed_event::{RestartableDelayedEvent, RestartableDelayedEventHooks};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::fault::{Fault, Result};
use std::rc::Rc;

/// `RestartableDelayedEvent` (RestartableDelayedEvent.java:9-11).
pub fn restartable_delayed_event_new_with(
    cx: &Cx,
    _world: World,
    owner: Player,
    delay_ms: i32,
    descriptor: &str,
    hooks: Rc<dyn RestartableDelayedEventHooks>,
) -> Result<RestartableDelayedEvent> {
    delayed_event::new(
        cx,
        Some(owner),
        i64::from(delay_ms),
        descriptor,
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Restartable(hooks),
    )
}

pub fn restartable_delayed_event_reset(cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
    let hooks = event::made(cx, this.0)?.reset.clone().ok_or_else(Fault::null)?;
    hooks.reset(cx, this)
}

pub fn restartable_delayed_event_stop(cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
    event::stop(cx, this.0)
}
