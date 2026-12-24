//! `ItemGemDef` (external/ItemGemDef.java) over the world image's record.

use crate::api::external::item_gem_def::ItemGemDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::GemDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemGemDef, f: impl FnOnce(&GemDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::GemDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.gems.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_gem_def_get_exp(cx: &Cx, this: ItemGemDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_gem_def_get_gem_id(cx: &Cx, this: ItemGemDef) -> Result<i32> {
    def(cx, this, |d| d.gem_id)
}

pub fn item_gem_def_get_req_level(cx: &Cx, this: ItemGemDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
