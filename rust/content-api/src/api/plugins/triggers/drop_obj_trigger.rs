use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.DropObjTrigger`.
pub trait DropObjTrigger {
    ///
    /// Called when a user drops an item
    ///
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _item: Item,
        _from_inventory: bool,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from dropping an item
    ///
    fn block_drop_obj(
        &self,
        cx: &Cx,
        _player: Player,
        _inv_index: i32,
        _item: Item,
        _from_inventory: bool,
    ) -> Result<bool>;
}
