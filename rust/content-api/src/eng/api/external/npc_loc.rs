//! `NPCLoc` (external/NPCLoc.java): an NPC's spawn, the engine's, named by its NPC.

use crate::api::external::npc_loc::NPCLoc;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_server::model::NpcId;

fn npc(this: NPCLoc) -> Result<NpcId> {
    if handles::is(this.0, Tag::NpcLoc) { Ok(NpcId(handles::payload(this.0) as u32)) } else { Err(Fault::null()) }
}

/// `NPCLoc.startX` (NPCLoc.java:65-67).
pub fn npc_loc_start_x(cx: &Cx, this: NPCLoc) -> Result<i32> {
    let n = npc(this)?;
    Ok(world(cx, |w| w.npc(n).loc.start_x))
}

/// `NPCLoc.startY` (NPCLoc.java:69-71).
pub fn npc_loc_start_y(cx: &Cx, this: NPCLoc) -> Result<i32> {
    let n = npc(this)?;
    Ok(world(cx, |w| w.npc(n).loc.start_y))
}
