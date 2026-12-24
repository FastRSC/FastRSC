#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemSmithingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemSmithingDef(pub Handle);
handle!(ItemSmithingDef);
impl ItemSmithingDef {
    pub fn get_amount(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_smithing_def::item_smithing_def_get_amount(cx, self)
    }
    pub fn get_item_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_smithing_def::item_smithing_def_get_item_id(cx, self)
    }
    pub fn get_required_bars(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_smithing_def::item_smithing_def_get_required_bars(cx, self)
    }
    pub fn get_required_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_smithing_def::item_smithing_def_get_required_level(cx, self)
    }
}
