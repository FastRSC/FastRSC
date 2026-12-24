use crate::api::model::container::item::Item;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.Bank`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bank(pub Handle);
handle!(Bank);
impl Bank {
    pub fn add(self, cx: &Cx, _item_to_add: Item) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_add(cx, self, _item_to_add)
    }
    pub fn add_item_bool(self, cx: &Cx, _item_to_add: Item, _update_client: bool) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_add_item_bool(cx, self, _item_to_add, _update_client)
    }
    pub fn can_hold(self, cx: &Cx, _item: Item) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_can_hold(cx, self, _item)
    }
    pub fn contains(self, cx: &Cx, _i: Option<Item>) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_contains(cx, self, _i)
    }
    pub fn count_id(self, cx: &Cx, _catalog_id: i32) -> Result<i32> {
        crate::eng::api::model::container::bank::bank_count_id(cx, self, _catalog_id)
    }
    pub fn get(self, cx: &Cx, _index: i32) -> Result<Option<Item>> {
        crate::eng::api::model::container::bank::bank_get(cx, self, _index)
    }
    pub fn get_items(self, cx: &Cx) -> Result<Option<List<Item>>> {
        crate::eng::api::model::container::bank::bank_get_items(cx, self)
    }
    pub fn has_item_id(self, cx: &Cx, _id: i32) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_has_item_id(cx, self, _id)
    }
    pub async fn quick_feature(self, cx: &Cx, _npc: Option<Npc>, _player: Player, _auction: bool) -> Result<()> {
        crate::eng::api::model::container::bank::bank_quick_feature(cx, self, _npc, _player, _auction).await
    }
    pub fn remove(self, cx: &Cx, _catalog_id: i32, _amount: i32, _update_client: bool) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_remove(cx, self, _catalog_id, _amount, _update_client)
    }
    pub fn remove_i32_i32(self, cx: &Cx, _catalog_id: i32, _amount: i32) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_remove_i32_i32(cx, self, _catalog_id, _amount)
    }
    pub fn remove_item(self, cx: &Cx, _item: Item) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_remove_item(cx, self, _item)
    }
    pub fn remove_item_bool(self, cx: &Cx, _item: Option<Item>, _update_client: bool) -> Result<bool> {
        crate::eng::api::model::container::bank::bank_remove_item_bool(cx, self, _item, _update_client)
    }
    pub fn size(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::bank::bank_size(cx, self)
    }
}
