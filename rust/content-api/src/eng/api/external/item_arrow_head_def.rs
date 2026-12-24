//! `ItemArrowHeadDef` (external/ItemArrowHeadDef.java) over the world image's record.

use crate::api::external::item_arrow_head_def::ItemArrowHeadDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::ArrowHeadDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemArrowHeadDef, f: impl FnOnce(&ArrowHeadDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::ArrowHeadDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.arrow_heads.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_arrow_head_def_get_arrow_id(cx: &Cx, this: ItemArrowHeadDef) -> Result<i32> {
    def(cx, this, |d| d.arrow_id)
}

pub fn item_arrow_head_def_get_exp(cx: &Cx, this: ItemArrowHeadDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_arrow_head_def_get_req_level(cx: &Cx, this: ItemArrowHeadDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
