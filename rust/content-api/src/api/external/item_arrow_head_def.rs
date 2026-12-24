#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemArrowHeadDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemArrowHeadDef(pub Handle);
handle!(ItemArrowHeadDef);
impl ItemArrowHeadDef {
    pub fn get_arrow_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_arrow_head_def::item_arrow_head_def_get_arrow_id(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_arrow_head_def::item_arrow_head_def_get_exp(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_arrow_head_def::item_arrow_head_def_get_req_level(cx, self)
    }
}
