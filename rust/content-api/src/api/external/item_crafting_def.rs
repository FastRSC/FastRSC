#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemCraftingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemCraftingDef(pub Handle);
handle!(ItemCraftingDef);
impl ItemCraftingDef {
    pub fn item_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_crafting_def::item_crafting_def_item_id(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_crafting_def::item_crafting_def_get_exp(cx, self)
    }
    pub fn get_item_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_crafting_def::item_crafting_def_get_item_id(cx, self)
    }
    pub fn get_req_gem(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_crafting_def::item_crafting_def_get_req_gem(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_crafting_def::item_crafting_def_get_req_level(cx, self)
    }
}
