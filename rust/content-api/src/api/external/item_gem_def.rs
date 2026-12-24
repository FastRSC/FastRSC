#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemGemDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemGemDef(pub Handle);
handle!(ItemGemDef);
impl ItemGemDef {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_gem_def::item_gem_def_get_exp(cx, self)
    }
    pub fn get_gem_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_gem_def::item_gem_def_get_gem_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_gem_def::item_gem_def_get_req_level(cx, self)
    }
}
