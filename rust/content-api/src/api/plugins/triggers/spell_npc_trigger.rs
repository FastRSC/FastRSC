use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.SpellNpcTrigger`.
pub trait SpellNpcTrigger {
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from ranging a player
    ///
    fn block_spell_npc(&self, cx: &Cx, _player: Player, _npc: Npc) -> Result<bool>;
}
