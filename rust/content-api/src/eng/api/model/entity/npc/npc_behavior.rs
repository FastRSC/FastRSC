//! `NpcBehavior` (model/entity/npc/NpcBehavior.java): a view of the engine's NPC AI for one NPC, which owns the
//! behaviour's state.

use crate::api::model::entity::npc::npc_behavior::NpcBehavior;
use crate::cx::Cx;
use crate::eng::engine;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};
use fastrsc_server::model::NpcId;

/// `NpcBehavior.retreat` (NpcBehavior.java:328-330), the engine's (`NpcAi.retreat`).
pub fn npc_behavior_retreat(cx: &Cx, this: NpcBehavior) -> Result<()> {
    if !handles::is(this.0, Tag::NpcBehavior) {
        return Err(Fault::null());
    }
    let n = NpcId(handles::payload(this.0) as u32);
    engine(cx, |w| fastrsc_server::npc::npc_ai::retreat(w, n))
}
