//! `DelayedEvent` (event/DelayedEvent.java): an event whose delay is given in milliseconds.

use crate::api::event::delayed_event::{DelayedEvent, DelayedEventHooks};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::eng::{handles, world};
use crate::fault::Result;
use crate::handle::HandleType;
use fastrsc_server::model::MobRef;
use std::rc::Rc;

/// `(int) Math.ceil((double) delayMs / (double) GAME_TICK)` (DelayedEvent.java:21).
pub(crate) fn ticks(cx: &Cx, delay_ms: i64) -> i64 {
    let tick = world(cx, |w| w.config.game.game_tick);
    i64::from((delay_ms as f64 / f64::from(tick)).ceil() as i32)
}

pub(crate) fn new<F: HandleType + 'static>(
    cx: &Cx,
    owner: Option<Player>,
    delay_ms: i64,
    descriptor: &str,
    strategy: DuplicationStrategy,
    run: Run,
) -> Result<F> {
    let owner = owner.map(|p| handles::player_id(p).map(MobRef::Player)).transpose()?;
    event::make(cx, owner, ticks(cx, delay_ms), descriptor, strategy, run)
}

pub fn delayed_event_new_with(
    cx: &Cx,
    _world: World,
    owner: Option<Player>,
    delay_ms: i64,
    descriptor: &str,
    hooks: Rc<dyn DelayedEventHooks>,
) -> Result<DelayedEvent> {
    new(cx, owner, delay_ms, descriptor, DuplicationStrategy::ALLOW_MULTIPLE, Run::Delayed(hooks))
}

pub fn delayed_event_new_world_player_i64_str_duplication_strategy_with(
    cx: &Cx,
    _world: World,
    owner: Player,
    delay_ms: i64,
    descriptor: &str,
    duplication_strategy: DuplicationStrategy,
    hooks: Rc<dyn DelayedEventHooks>,
) -> Result<DelayedEvent> {
    new(cx, Some(owner), delay_ms, descriptor, duplication_strategy, Run::Delayed(hooks))
}

pub fn delayed_event_running(cx: &Cx, this: DelayedEvent) -> Result<bool> {
    event::running(cx, this.0)
}

/// `running = value`: a stop the store is told of, or the event due again.
pub fn delayed_event_set_running(cx: &Cx, this: DelayedEvent, value: bool) -> Result<()> {
    if !value {
        return event::stop(cx, this.0);
    }
    let id = event::made(cx, this.0)?.id();
    world(cx, |w| w.restart_event(id));
    Ok(())
}

pub fn delayed_event_get_owner(cx: &Cx, this: DelayedEvent) -> Result<Option<Player>> {
    Ok(event::made(cx, this.0)?.owner_player())
}

pub fn delayed_event_get_world(_cx: &Cx, _this: DelayedEvent) -> Result<World> {
    Ok(crate::eng::api::model::world::world::handle())
}

pub fn delayed_event_should_remove(cx: &Cx, this: DelayedEvent) -> Result<bool> {
    Ok(!event::running(cx, this.0)?)
}

pub fn delayed_event_stop(cx: &Cx, this: DelayedEvent) -> Result<()> {
    event::stop(cx, this.0)
}
