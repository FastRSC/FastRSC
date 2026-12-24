use crate::api::model::container::item::Item;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.UseNpcTrigger`.
pub trait UseNpcTrigger {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, _player: Player, _npc: Npc, _item: Item) -> ScriptFuture<'a, ()>;
    fn block_use_npc(&self, cx: &Cx, _player: Player, _npc: Npc, _item: Item) -> Result<bool>;
}
