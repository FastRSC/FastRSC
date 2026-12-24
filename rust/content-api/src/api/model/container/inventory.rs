use crate::api::model::container::item::Item;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.Inventory`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Inventory(pub Handle);
handle!(Inventory);
impl Inventory {
    pub fn add(self, cx: &Cx, _item: Option<Item>) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_add(cx, self, _item)
    }
    pub fn add_item_bool(self, cx: &Cx, _item_to_add: Option<Item>, _send_inventory: bool) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_add_item_bool(cx, self, _item_to_add, _send_inventory)
    }
    pub fn contains(self, cx: &Cx, _i: Item) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_contains(cx, self, _i)
    }
    pub fn count_id(self, cx: &Cx, _id: i32, _noted: Option<bool>) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_count_id(cx, self, _id, _noted)
    }
    pub fn count_id_i32(self, cx: &Cx, _id: i32) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_count_id_i32(cx, self, _id)
    }
    pub fn full(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_full(cx, self)
    }
    pub fn get(self, cx: &Cx, _index: i32) -> Result<Option<Item>> {
        crate::eng::api::model::container::inventory::inventory_get(cx, self, _index)
    }
    pub fn get_free_slots(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_get_free_slots(cx, self)
    }
    pub fn get_items(self, cx: &Cx) -> Result<List<Item>> {
        crate::eng::api::model::container::inventory::inventory_get_items(cx, self)
    }
    pub fn get_last_index_by_id(self, cx: &Cx, _id: i32, _want_noted: Option<bool>) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_get_last_index_by_id(cx, self, _id, _want_noted)
    }
    pub fn get_last_index_by_id_i32(self, cx: &Cx, _id: i32) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_get_last_index_by_id_i32(cx, self, _id)
    }
    pub fn has_catalog_id(self, cx: &Cx, _id: i32) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_has_catalog_id(cx, self, _id)
    }
    pub fn has_catalog_id_i32_bool(self, cx: &Cx, _id: i32, _noted: bool) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_has_catalog_id_i32_bool(cx, self, _id, _noted)
    }
    pub fn has_in_inventory(self, cx: &Cx, _id: i32) -> Result<bool> {
        crate::eng::api::model::container::inventory::inventory_has_in_inventory(cx, self, _id)
    }
    pub fn size(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::inventory::inventory_size(cx, self)
    }
}
