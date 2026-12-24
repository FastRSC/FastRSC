use crate::api::model::container::item::Item;
use crate::api::model::struct_::equip_request::EquipRequest;
use crate::api::model::struct_::unequip_request::UnequipRequest;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.Equipment`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Equipment(pub Handle);
handle!(Equipment);
impl Equipment {
    pub fn add(self, cx: &Cx, _item: Item) -> Result<i32> {
        crate::eng::api::model::container::equipment::equipment_add(cx, self, _item)
    }
    pub fn equip_item(self, cx: &Cx, _request: EquipRequest) -> Result<bool> {
        crate::eng::api::model::container::equipment::equipment_equip_item(cx, self, _request)
    }
    pub fn get(self, cx: &Cx, _slot_id: i32) -> Result<Option<Item>> {
        crate::eng::api::model::container::equipment::equipment_get(cx, self, _slot_id)
    }
    pub fn get_neck_item(self, cx: &Cx) -> Result<Option<Item>> {
        crate::eng::api::model::container::equipment::equipment_get_neck_item(cx, self)
    }
    pub fn has_catalog_id(self, cx: &Cx, _catalog_id: i32) -> Result<bool> {
        crate::eng::api::model::container::equipment::equipment_has_catalog_id(cx, self, _catalog_id)
    }
    pub fn has_equipped(self, cx: &Cx, _id: i32) -> Result<bool> {
        crate::eng::api::model::container::equipment::equipment_has_equipped(cx, self, _id)
    }
    pub fn remove(self, cx: &Cx, _item: Option<Item>, _amount: i32) -> Result<i32> {
        crate::eng::api::model::container::equipment::equipment_remove(cx, self, _item, _amount)
    }
    pub fn search_equipment_for_item(self, cx: &Cx, _id: i32) -> Result<i32> {
        crate::eng::api::model::container::equipment::equipment_search_equipment_for_item(cx, self, _id)
    }
    pub fn unequip_item(self, cx: &Cx, _request: UnequipRequest, _update_client: bool) -> Result<bool> {
        crate::eng::api::model::container::equipment::equipment_unequip_item(cx, self, _request, _update_client)
    }
    pub fn unequip_item_unequip_request(self, cx: &Cx, _request: UnequipRequest) -> Result<bool> {
        crate::eng::api::model::container::equipment::equipment_unequip_item_unequip_request(cx, self, _request)
    }
}
pub const SLOT_COUNT: i32 = 14;

/// `fastrsc.content.api.model.container.Equipment.EquipmentSlot`.
java_enum!(EquipmentSlot {
    SLOT_LARGE_HELMET,
    SLOT_PLATE_BODY,
    SLOT_PLATE_LEGS,
    SLOT_OFFHAND,
    SLOT_MAINHAND,
    SLOT_MEDIUM_HELMET,
    SLOT_CHAIN_BODY,
    SLOT_SKIRT,
    SLOT_GLOVES,
    SLOT_BOOTS,
    SLOT_NECK,
    SLOT_CAPE,
    SLOT_AMMO,
    SLOT_RING
});
impl EquipmentSlot {
    pub fn get_index(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::equipment::equipment_slot_get_index(cx, self)
    }
}
