use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerRangeNpcTrigger`.
pub trait PlayerRangeNpcTrigger {
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from ranging a player
    ///
    fn block_player_range_npc(&self, cx: &Cx, _player: Player, _npc: Npc) -> Result<bool>;
}
