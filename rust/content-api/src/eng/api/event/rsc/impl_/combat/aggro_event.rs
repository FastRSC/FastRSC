//! `AggroEvent` (event/rsc/impl/combat/AggroEvent.java): its constructor runs the NPC's aggro scripts and marks them
//! run; its run does nothing, and its callers never add it.

use crate::api::event::rsc::impl_::combat::aggro_event::AggroEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};

/// The object `new AggroEvent` makes, which nothing adds and nothing reads.
struct AggroEventObj;

/// `new AggroEvent(world, npc, mob)` (AggroEvent.java:13-19): the aggro scripts (`Combat.aggroScripts`), then the
/// NPC's mark.
pub fn aggro_event_new(cx: &Cx, _world: World, npc: Option<Npc>, mob: Mob) -> Result<AggroEvent> {
    let victim = handles::mob_ref(mob)?;
    let n = handles::npc_id(npc.ok_or_else(Fault::null)?)?;
    engine(cx, |w| fastrsc_server::combat::aggro_scripts(w, n, victim))?;
    world(cx, |w| w.npc_mut(n).executed_aggro_script = true);
    Ok(cx.content().heap.alloc(AggroEventObj))
}
