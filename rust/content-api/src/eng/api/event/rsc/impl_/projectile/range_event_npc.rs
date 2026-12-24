//! `RangeEventNpc` (event/rsc/impl/projectile/RangeEventNpc.java): an NPC ranging a mob, every tick, then every third,
//! its run the engine's (`NpcRanging`). Its `equals` (:26-32) never decides anything: it has no `hashCode` to go with
//! it, and every event of its strategy is its own key.

use crate::api::event::rsc::impl_::projectile::range_event_npc::RangeEventNpc;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result};
use fastrsc_server::model::{MobRef, NpcId};

/// The store's name of the event, its class's (GameEvent.java:69-75).
const CLASS: &str = "fastrsc.content.api.event.rsc.impl.projectile.RangeEventNpc";

/// The event's owner and victim, until an NPC is given it (`Mob.setRangeEventNpc`).
pub(crate) struct RangeEventNpcObj {
    owner: Option<NpcId>,
    victim: Option<MobRef>,
}

/// `new RangeEventNpc(world, owner, victim)` (RangeEventNpc.java:21-24).
pub fn range_event_npc_new(cx: &Cx, _world: World, owner: Option<Npc>, victim: Option<Mob>) -> Result<RangeEventNpc> {
    let owner = owner.map(handles::npc_id).transpose()?;
    let victim = victim.map(handles::mob_ref).transpose()?;
    Ok(cx.content().heap.alloc(RangeEventNpcObj { owner, victim }))
}

/// `Mob.setRangeEventNpc` (Mob.java:885-891), the engine's (`NpcRanging.start`): the NPC's last one stopped, this
/// one the NPC's and in the store. Content gives one only to the NPC it made it for (Admins.java:2594, :2839).
pub(crate) fn set(cx: &Cx, n: NpcId, event: RangeEventNpc) -> Result<()> {
    let made = cx.content().heap.get::<RangeEventNpcObj>(event.0)?;
    if made.owner != Some(n) {
        return Err(Fault::from(fastrsc_server::not_built::unreachable(
            "content gives a range event only to the NPC it made it for (Admins.java:2594, :2839)",
        )));
    }
    let victim = made.victim.ok_or_else(Fault::null)?;
    world(cx, |w| fastrsc_server::combat::npc_ranging::start_named(w, n, victim, CLASS));
    Ok(())
}
