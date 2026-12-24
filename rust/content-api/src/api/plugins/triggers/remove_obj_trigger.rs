use crate::api::model::entity::player::player::Player;
use crate::api::model::struct_::unequip_request::UnequipRequest;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.RemoveObjTrigger`.
pub trait RemoveObjTrigger {
    fn on_remove_obj<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _request: UnequipRequest,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from unwielding an item
    ///
    fn block_remove_obj(&self, cx: &Cx, _player: Player, _inv_index: i32, _request: UnequipRequest) -> Result<bool>;
}
