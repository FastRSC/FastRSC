//! `SingleEvent` (event/SingleEvent.java): a delayed event that runs once.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::single_event::{SingleEvent, SingleEventHooks};
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::fault::Result;
use std::rc::Rc;

pub fn single_event_new_with(
    cx: &Cx,
    _world: World,
    owner: Option<Player>,
    delay: i32,
    descriptor: &str,
    hooks: Rc<dyn SingleEventHooks>,
) -> Result<SingleEvent> {
    delayed_event::new(cx, owner, i64::from(delay), descriptor, DuplicationStrategy::ALLOW_MULTIPLE, Run::Single(hooks))
}

pub fn single_event_new_world_player_i32_str_duplication_strategy_with(
    cx: &Cx,
    _world: World,
    owner: Option<Player>,
    delay: i32,
    descriptor: &str,
    duplication_strategy: DuplicationStrategy,
    hooks: Rc<dyn SingleEventHooks>,
) -> Result<SingleEvent> {
    delayed_event::new(cx, owner, i64::from(delay), descriptor, duplication_strategy, Run::Single(hooks))
}

pub fn single_event_get_owner(cx: &Cx, this: SingleEvent) -> Result<Option<Player>> {
    Ok(event::made(cx, this.0)?.owner_player())
}

pub fn single_event_get_world(_cx: &Cx, _this: SingleEvent) -> Result<World> {
    Ok(crate::eng::api::model::world::world::handle())
}

pub fn single_event_stop(cx: &Cx, this: SingleEvent) -> Result<()> {
    event::stop(cx, this.0)
}
