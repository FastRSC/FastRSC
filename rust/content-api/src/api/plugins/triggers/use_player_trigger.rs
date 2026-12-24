use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.UsePlayerTrigger`.
pub trait UsePlayerTrigger {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _other_player: Player,
        _item: Item,
    ) -> ScriptFuture<'a, ()>;
    fn block_use_player(&self, cx: &Cx, _player: Player, _other_player: Player, _item: Item) -> Result<bool>;
}
