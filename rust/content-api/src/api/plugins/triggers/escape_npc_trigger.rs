use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.EscapeNpcTrigger`.
pub trait EscapeNpcTrigger {
    ///
    /// Called when a player runs from npc
    ///
    /// @param player
    /// @param npc
    ///
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from running from npc
    ///
    fn block_escape_npc(&self, cx: &Cx, _player: Player, _npc: Npc) -> Result<bool>;
}
