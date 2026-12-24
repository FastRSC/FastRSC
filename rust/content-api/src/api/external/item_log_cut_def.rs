#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemLogCutDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemLogCutDef(pub Handle);
handle!(ItemLogCutDef);
impl ItemLogCutDef {
    pub fn get_longbow_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_longbow_exp(cx, self)
    }
    pub fn get_longbow_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_longbow_id(cx, self)
    }
    pub fn get_longbow_lvl(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_longbow_lvl(cx, self)
    }
    pub fn get_shaft_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_shaft_exp(cx, self)
    }
    pub fn get_shaft_lvl(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_shaft_lvl(cx, self)
    }
    pub fn get_shortbow_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_shortbow_exp(cx, self)
    }
    pub fn get_shortbow_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_shortbow_id(cx, self)
    }
    pub fn get_shortbow_lvl(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_log_cut_def::item_log_cut_def_get_shortbow_lvl(cx, self)
    }
}
