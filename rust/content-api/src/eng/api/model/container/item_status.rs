//! `ItemStatus` (model/container/ItemStatus.java): an item's own state, the engine's item.

use crate::api::model::container::item_status::ItemStatus;
use crate::cx::Cx;
use crate::eng::objects::ItemObj;
use crate::fault::Result;

/// `ItemStatus.getNoted` (ItemStatus.java).
pub fn item_status_get_noted(cx: &Cx, this: ItemStatus) -> Result<bool> {
    Ok(cx.content().heap.get::<ItemObj>(this.0)?.item.noted())
}

pub fn item_status_set_noted(cx: &Cx, this: ItemStatus, noted: bool) -> Result<()> {
    cx.content().heap.get::<ItemObj>(this.0)?.item.set_noted(noted);
    Ok(())
}

pub fn item_status_set_amount(cx: &Cx, this: ItemStatus, amount: i32) -> Result<()> {
    cx.content().heap.get::<ItemObj>(this.0)?.item.set_amount(amount);
    Ok(())
}
