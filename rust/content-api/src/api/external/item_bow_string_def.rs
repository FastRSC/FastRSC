#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemBowStringDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemBowStringDef(pub Handle);
handle!(ItemBowStringDef);
impl ItemBowStringDef {
    pub fn get_bow_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_bow_string_def::item_bow_string_def_get_bow_id(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_bow_string_def::item_bow_string_def_get_exp(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_bow_string_def::item_bow_string_def_get_req_level(cx, self)
    }
}
