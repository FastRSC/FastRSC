use crate::api::model::entity::player::player::Player;
use crate::api::model::struct_::equip_request::EquipRequest;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.WearObjTrigger`.
pub trait WearObjTrigger {
    fn on_wear_obj<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _request: EquipRequest,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from wielding an item
    ///
    fn block_wear_obj(&self, cx: &Cx, _player: Player, _inv_index: i32, _request: EquipRequest) -> Result<bool>;
}
