#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemDartTipDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemDartTipDef(pub Handle);
handle!(ItemDartTipDef);
impl ItemDartTipDef {
    pub fn get_dart_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_dart_tip_def::item_dart_tip_def_get_dart_id(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_dart_tip_def::item_dart_tip_def_get_exp(cx, self)
    }
}
