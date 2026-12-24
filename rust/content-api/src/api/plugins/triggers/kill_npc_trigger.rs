use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.KillNpcTrigger`.
pub trait KillNpcTrigger {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to prevent the default action on a npcs death (no loot) //yeah. well. i still think it should control whole death.
    ///
    fn block_kill_npc(&self, cx: &Cx, _player: Player, _npc: Npc) -> Result<bool>;
}
