//! `ItemSmithingDef` (external/ItemSmithingDef.java) over the world image's record.

use crate::api::external::item_smithing_def::ItemSmithingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::SmithingDef;

fn def<R>(cx: &Cx, this: ItemSmithingDef, f: impl FnOnce(&SmithingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::SmithingDef) {
        return Err(Fault::null());
    }
    let at = handles::payload(this.0) as usize;
    world(cx, |w| w.image.definitions.item_smithing.get(at).map(f)).ok_or_else(Fault::null)
}

pub fn item_smithing_def_get_amount(cx: &Cx, this: ItemSmithingDef) -> Result<i32> {
    def(cx, this, |d| d.amount)
}

pub fn item_smithing_def_get_item_id(cx: &Cx, this: ItemSmithingDef) -> Result<i32> {
    def(cx, this, |d| d.item_id)
}

pub fn item_smithing_def_get_required_bars(cx: &Cx, this: ItemSmithingDef) -> Result<i32> {
    def(cx, this, |d| d.bars)
}

pub fn item_smithing_def_get_required_level(cx: &Cx, this: ItemSmithingDef) -> Result<i32> {
    def(cx, this, |d| d.level)
}
