//! `SingleTickEvent` (event/rsc/SingleTickEvent.java): an action run once, when due.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::single_tick_event::{SingleTickEvent, SingleTickEventHooks};
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::eng::handles;
use crate::fault::Result;
use std::rc::Rc;

/// `SingleTickEvent(world, owner, ticks, description)` (SingleTickEvent.java:10-12): one per owner.
pub fn single_tick_event_new_with(
    cx: &Cx,
    _world: World,
    owner: Mob,
    ticks: i32,
    description: &str,
    hooks: Rc<dyn SingleTickEventHooks>,
) -> Result<SingleTickEvent> {
    let owner = handles::mob_ref(owner)?;
    event::make(cx, Some(owner), i64::from(ticks), description, DuplicationStrategy::ONE_PER_MOB, Run::Tick(hooks))
}
