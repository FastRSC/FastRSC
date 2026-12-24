//! `ImmediateEvent` (event/rsc/ImmediateEvent.java): a single run in the next pass.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::immediate_event::{ImmediateEvent, ImmediateEventHooks};
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::fault::Result;
use std::rc::Rc;

/// `ImmediateEvent(world, descriptor)` (ImmediateEvent.java:8-14): no owner, one per mob as `SingleTickEvent` has it
/// (SingleTickEvent.java:10-12).
pub fn immediate_event_new_with(
    cx: &Cx,
    _world: World,
    descriptor: &str,
    hooks: Rc<dyn ImmediateEventHooks>,
) -> Result<ImmediateEvent> {
    event::make(cx, None, 0, descriptor, DuplicationStrategy::ONE_PER_MOB, Run::Immediate(hooks))
}
