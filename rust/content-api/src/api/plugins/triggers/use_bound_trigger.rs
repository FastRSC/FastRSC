use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.UseBoundTrigger`.
pub trait UseBoundTrigger {
    ///
    /// Called when a user uses an inventory item on an game object
    ///
    fn on_use_bound<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _game_object: GameObject,
        _item: Item,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to prevent a user when he uses an inventory item on an game object
    ///
    fn block_use_bound(&self, cx: &Cx, _player: Player, _game_object: GameObject, _item: Item) -> Result<bool>;
}
