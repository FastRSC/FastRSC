use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.UseInvTrigger`.
pub trait UseInvTrigger {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _item1: Item,
        _item2: Item,
    ) -> ScriptFuture<'a, ()>;
    fn block_use_inv(&self, cx: &Cx, _player: Player, _inv_index: i32, _item1: Item, _item2: Item) -> Result<bool>;
}
