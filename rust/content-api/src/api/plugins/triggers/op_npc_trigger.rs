use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.OpNpcTrigger`.
pub trait OpNpcTrigger {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc, _command: String) -> ScriptFuture<'a, ()>;
    fn block_op_npc(&self, cx: &Cx, _player: Player, _npc: Npc, _command: String) -> Result<bool>;
}
