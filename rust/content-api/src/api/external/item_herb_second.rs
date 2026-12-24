#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemHerbSecond`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemHerbSecond(pub Handle);
handle!(ItemHerbSecond);
impl ItemHerbSecond {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_second::item_herb_second_get_exp(cx, self)
    }
    pub fn get_potion_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_second::item_herb_second_get_potion_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_second::item_herb_second_get_req_level(cx, self)
    }
    pub fn get_unfinished_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_herb_second::item_herb_second_get_unfinished_id(cx, self)
    }
}
