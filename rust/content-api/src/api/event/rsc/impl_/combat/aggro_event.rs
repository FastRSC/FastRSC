use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.combat.AggroEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AggroEvent(pub Handle);
handle!(AggroEvent);
impl AggroEvent {
    pub fn new(cx: &Cx, _world: World, _npc: Option<Npc>, _mob: Mob) -> Result<AggroEvent> {
        crate::eng::api::event::rsc::impl_::combat::aggro_event::aggro_event_new(cx, _world, _npc, _mob)
    }
}
