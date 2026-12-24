use crate::api::model::container::item::Item;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.UseObjTrigger`.
pub trait UseObjTrigger {
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, _player: Player, _item: GroundItem, _my_item: Item)
    -> ScriptFuture<'a, ()>;
    fn block_use_obj(&self, cx: &Cx, _player: Player, _item: GroundItem, _my_item: Item) -> Result<bool>;
}
