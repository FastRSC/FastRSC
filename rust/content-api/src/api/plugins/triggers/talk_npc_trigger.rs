use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.TalkNpcTrigger`.
pub trait TalkNpcTrigger {
    ///
    /// Called when a player talks to a npc
    ///
    /// @param player
    /// @param npc
    ///
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to block a player from talking to a npc
    ///
    fn block_talk_npc(&self, cx: &Cx, _player: Player, _npc: Npc) -> Result<bool>;
}
