//! `ItemLoc` (external/ItemLoc.java): a ground item's spawn, made by content or read off a ground item.

use crate::api::external::item_loc::ItemLoc;
use crate::cx::Cx;
use crate::fault::Result;
use std::rc::Rc;

pub(crate) struct LocObj {
    pub loc: fastrsc_world::spawn::ItemLoc,
}

pub(crate) fn made(cx: &Cx, loc: fastrsc_world::spawn::ItemLoc) -> ItemLoc {
    cx.content().heap.alloc(LocObj { loc })
}

pub(crate) fn get(cx: &Cx, this: ItemLoc) -> Result<Rc<LocObj>> {
    cx.content().heap.get::<LocObj>(this.0)
}

/// `new ItemLoc(id, x, y, amount, respawnTime)` (ItemLoc.java:31-33).
pub fn item_loc_new(cx: &Cx, id: i32, x: i32, y: i32, amount: i32, respawn_time: i32) -> Result<ItemLoc> {
    Ok(made(cx, fastrsc_world::spawn::ItemLoc { id, x, y, amount, respawn_time }))
}

pub fn item_loc_get_id(cx: &Cx, this: ItemLoc) -> Result<i32> {
    Ok(get(cx, this)?.loc.id)
}
