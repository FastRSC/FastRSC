#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemCookingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemCookingDef(pub Handle);
handle!(ItemCookingDef);
impl ItemCookingDef {
    pub fn get_burned_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_cooking_def::item_cooking_def_get_burned_id(cx, self)
    }
    pub fn get_cooked_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_cooking_def::item_cooking_def_get_cooked_id(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_cooking_def::item_cooking_def_get_exp(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_cooking_def::item_cooking_def_get_req_level(cx, self)
    }
}
