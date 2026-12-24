// Translated from fastrsc/content/api/model/entity/npc/NpcInteraction.java by tools/content-tools (RustPort); not edited by hand.

use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(NpcInteraction {
    NPC_ATTACK,
    NPC_TALK_TO,
    NPC_OP,
    NPC_USE_ITEM,
    NPC_KILL,
    NPC_CAST_SPELL,
    NPC_GNOMEBALL_OP
});
impl NpcInteraction {
    pub fn set_interactions(
        cx: &Cx,
        npc: Option<Npc>,
        player: Option<Player>,
        interaction: NpcInteraction,
    ) -> Result<()> {
        nn(&npc)?.set_interacting_player(cx, player)?;
        nn(&player)?.set_interacting_npc(cx, npc)?;
        nn(&npc)?.set_npc_interaction(cx, Some(interaction))?;
        nn(&player)?.set_npc_interaction(cx, Some(interaction))?;
        Ok(())
    }
}
