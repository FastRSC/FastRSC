use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.OpInvTrigger`.
pub trait OpInvTrigger {
    ///
    /// Called when a user performs an inventory action
    ///
    /// @param player
    /// @param invIndex
    /// @param item
    ///
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _item: Item,
        _command: String,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to prevent inventory action
    ///
    fn block_op_inv(&self, cx: &Cx, _player: Player, _inv_index: i32, _item: Item, _command: String) -> Result<bool>;
}
