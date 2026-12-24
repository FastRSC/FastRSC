use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.TakeObjTrigger`.
pub trait TakeObjTrigger {
    ///
    /// Called when a user picks up an item
    ///
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, _player: Player, _ground_item: GroundItem) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from picking up an item
    ///
    fn block_take_obj(&self, cx: &Cx, _player: Player, _ground_item: GroundItem) -> Result<bool>;
}
