use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.AttackNpcTrigger`.
pub trait AttackNpcTrigger {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _affectedmob: Npc) -> ScriptFuture<'a, ()>;
    fn block_attack_npc(&self, cx: &Cx, _player: Player, _affectedmob: Npc) -> Result<bool>;
}
