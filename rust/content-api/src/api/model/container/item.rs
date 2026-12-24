use crate::api::external::item_cooking_def::ItemCookingDef;
use crate::api::external::item_definition::ItemDefinition;
use crate::api::external::item_un_ident_herb_def::ItemUnIdentHerbDef;
use crate::api::model::container::item_status::ItemStatus;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.Item`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Item(pub Handle);
handle!(Item);
impl Item {
    pub fn can_level_dependent_heal(self, cx: &Cx, _world: World) -> Result<bool> {
        crate::eng::api::model::container::item::item_can_level_dependent_heal(cx, self, _world)
    }
    pub fn eating_heals(self, cx: &Cx, _world: World) -> Result<i32> {
        crate::eng::api::model::container::item::item_eating_heals(cx, self, _world)
    }
    pub fn equals(self, cx: &Cx, _o: Obj) -> Result<bool> {
        crate::eng::api::model::container::item::item_equals(cx, self, _o)
    }
    pub fn get_amount(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::item::item_get_amount(cx, self)
    }
    pub fn get_catalog_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::container::item::item_get_catalog_id(cx, self)
    }
    pub fn get_cooking_def(self, cx: &Cx, _world: World) -> Result<Option<ItemCookingDef>> {
        crate::eng::api::model::container::item::item_get_cooking_def(cx, self, _world)
    }
    pub fn get_def(self, cx: &Cx, _world: World) -> Result<Option<ItemDefinition>> {
        crate::eng::api::model::container::item::item_get_def(cx, self, _world)
    }
    pub fn get_item_id(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::container::item::item_get_item_id(cx, self)
    }
    pub fn get_item_status(self, cx: &Cx) -> Result<ItemStatus> {
        crate::eng::api::model::container::item::item_get_item_status(cx, self)
    }
    pub fn get_noted(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::container::item::item_get_noted(cx, self)
    }
    pub fn get_un_ident_herb_def(self, cx: &Cx, _world: World) -> Result<Option<ItemUnIdentHerbDef>> {
        crate::eng::api::model::container::item::item_get_un_ident_herb_def(cx, self, _world)
    }
    pub fn is_edible(self, cx: &Cx, _world: World) -> Result<bool> {
        crate::eng::api::model::container::item::item_is_edible(cx, self, _world)
    }
    pub fn is_wielded(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::container::item::item_is_wielded(cx, self)
    }
    pub fn new(cx: &Cx, _catalog_id: i32) -> Result<Item> {
        crate::eng::api::model::container::item::item_new(cx, _catalog_id)
    }
    pub fn new_i32_i32(cx: &Cx, _catalog_id: i32, _amount: i32) -> Result<Item> {
        crate::eng::api::model::container::item::item_new_i32_i32(cx, _catalog_id, _amount)
    }
    pub fn new_i32_i32_bool(cx: &Cx, _catalog_id: i32, _amount: i32, _noted: bool) -> Result<Item> {
        crate::eng::api::model::container::item::item_new_i32_i32_bool(cx, _catalog_id, _amount, _noted)
    }
    pub fn new_i32_i32_bool_i64(cx: &Cx, _catalog_id: i32, _amount: i32, _noted: bool, _item_id: i64) -> Result<Item> {
        crate::eng::api::model::container::item::item_new_i32_i32_bool_i64(cx, _catalog_id, _amount, _noted, _item_id)
    }
    pub fn set_catalog_id(self, cx: &Cx, _newid: i32) -> Result<()> {
        crate::eng::api::model::container::item::item_set_catalog_id(cx, self, _newid)
    }
    pub fn set_wielded(self, cx: &Cx, _wielded: bool) -> Result<()> {
        crate::eng::api::model::container::item::item_set_wielded(cx, self, _wielded)
    }
}
