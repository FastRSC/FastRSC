use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.struct.EquipRequest`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EquipRequest(pub Handle);
handle!(EquipRequest);
impl EquipRequest {
    pub fn player(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::model::struct_::equip_request::equip_request_player(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _player: Player,
        _item: Option<Item>,
        _type_: RequestType,
        _sound: bool,
    ) -> Result<EquipRequest> {
        crate::eng::api::model::struct_::equip_request::equip_request_new(cx, _player, _item, _type_, _sound)
    }
}

/// `fastrsc.content.api.model.struct.EquipRequest.RequestType`.
java_enum!(RequestType { FROM_INVENTORY, FROM_BANK });
