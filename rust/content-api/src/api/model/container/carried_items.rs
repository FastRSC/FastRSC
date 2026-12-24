use crate::api::model::container::equipment::Equipment;
use crate::api::model::container::inventory::Inventory;
use crate::api::model::container::item::Item;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.CarriedItems`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CarriedItems(pub Handle);
handle!(CarriedItems);
impl CarriedItems {
    pub fn get_equipment(self, cx: &Cx) -> Result<Equipment> {
        crate::eng::api::model::container::carried_items::carried_items_get_equipment(cx, self)
    }
    pub fn get_inventory(self, cx: &Cx) -> Result<Inventory> {
        crate::eng::api::model::container::carried_items::carried_items_get_inventory(cx, self)
    }
    pub fn has_catalog_id(self, cx: &Cx, _catalog_id: i32, _noted: Option<bool>) -> Result<bool> {
        crate::eng::api::model::container::carried_items::carried_items_has_catalog_id(cx, self, _catalog_id, _noted)
    }
    pub fn has_catalog_id_i32(self, cx: &Cx, _catalog_id: i32) -> Result<bool> {
        crate::eng::api::model::container::carried_items::carried_items_has_catalog_id_i32(cx, self, _catalog_id)
    }
    pub fn remove(self, cx: &Cx, _item: Option<Item>) -> Result<i64> {
        crate::eng::api::model::container::carried_items::carried_items_remove(cx, self, _item)
    }
    pub fn remove_item_bool(self, cx: &Cx, _item: Option<Item>, _update_client: bool) -> Result<i64> {
        crate::eng::api::model::container::carried_items::carried_items_remove_item_bool(
            cx,
            self,
            _item,
            _update_client,
        )
    }
    pub fn remove_items(self, cx: &Cx, _items: &[Item]) -> Result<bool> {
        crate::eng::api::model::container::carried_items::carried_items_remove_items(cx, self, _items)
    }
    pub fn shatter(self, cx: &Cx, _item: Item) -> Result<()> {
        crate::eng::api::model::container::carried_items::carried_items_shatter(cx, self, _item)
    }
}
