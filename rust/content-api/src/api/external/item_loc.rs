#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemLoc`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemLoc(pub Handle);
handle!(ItemLoc);
impl ItemLoc {
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_loc::item_loc_get_id(cx, self)
    }
    pub fn new(cx: &Cx, _id: i32, _x: i32, _y: i32, _amount: i32, _respawn_time: i32) -> Result<ItemLoc> {
        crate::eng::api::external::item_loc::item_loc_new(cx, _id, _x, _y, _amount, _respawn_time)
    }
}
