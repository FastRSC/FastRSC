use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.projectile.RangeEventNpc`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RangeEventNpc(pub Handle);
handle!(RangeEventNpc);
impl RangeEventNpc {
    pub fn new(cx: &Cx, _world: World, _owner: Option<Npc>, _victim: Option<Mob>) -> Result<RangeEventNpc> {
        crate::eng::api::event::rsc::impl_::projectile::range_event_npc::range_event_npc_new(
            cx, _world, _owner, _victim,
        )
    }
}
