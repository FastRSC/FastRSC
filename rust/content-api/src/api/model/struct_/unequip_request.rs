use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.struct.UnequipRequest`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UnequipRequest(pub Handle);
handle!(UnequipRequest);
impl UnequipRequest {
    pub fn item(self, cx: &Cx) -> Result<Option<Item>> {
        crate::eng::api::model::struct_::unequip_request::unequip_request_item(cx, self)
    }
    pub fn player(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::model::struct_::unequip_request::unequip_request_player(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _player: Option<Player>,
        _item: Option<Item>,
        _type_: RequestType,
        _sound: bool,
    ) -> Result<UnequipRequest> {
        crate::eng::api::model::struct_::unequip_request::unequip_request_new(cx, _player, _item, _type_, _sound)
    }
}

/// `fastrsc.content.api.model.struct.UnequipRequest.RequestType`.
java_enum!(RequestType { FROM_INVENTORY, FROM_EQUIPMENT, FROM_BANK, CHECK_IF_EQUIPMENT_TAB });
