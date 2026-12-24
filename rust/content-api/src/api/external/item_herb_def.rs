#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemHerbDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemHerbDef(pub Handle);
handle!(ItemHerbDef);
impl ItemHerbDef {
    pub fn get_potion_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_def::item_herb_def_get_potion_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_def::item_herb_def_get_req_level(cx, self)
    }
}
