#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemUnIdentHerbDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemUnIdentHerbDef(pub Handle);
handle!(ItemUnIdentHerbDef);
impl ItemUnIdentHerbDef {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_un_ident_herb_def::item_un_ident_herb_def_get_exp(cx, self)
    }
    pub fn get_level_required(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_un_ident_herb_def::item_un_ident_herb_def_get_level_required(cx, self)
    }
    pub fn get_new_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_un_ident_herb_def::item_un_ident_herb_def_get_new_id(cx, self)
    }
}
