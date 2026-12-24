//! `ItemBowStringDef` (external/ItemBowStringDef.java) over the world image's record.

use crate::api::external::item_bow_string_def::ItemBowStringDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::BowStringDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemBowStringDef, f: impl FnOnce(&BowStringDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::BowStringDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.bow_string.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_bow_string_def_get_bow_id(cx: &Cx, this: ItemBowStringDef) -> Result<i32> {
    def(cx, this, |d| d.bow_id)
}

pub fn item_bow_string_def_get_exp(cx: &Cx, this: ItemBowStringDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_bow_string_def_get_req_level(cx: &Cx, this: ItemBowStringDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
